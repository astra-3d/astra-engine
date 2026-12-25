//! Keeps the cells around the camera in the scene of the renderer.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ae_gem_terrain::{Land, ShownLand};
use ae_gem_vegetation::{CellId, Garden, PlantKind, ShownPlants};
use astra_engine_client::math::Affine3A;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{ManyId, MeshId, Unfinished, View};
use astra_engine_client::scene::Shown;
use astra_engine_client::world::SECTOR_SIZE;

use crate::work::{Done, Key, Order, Workers};

/// Plants that come into the scene in one frame, so that no frame takes much longer than others.
const PER_FRAME: usize = 50_000;
/// The camera moves so far, in metres, before somebody looks at the cells again.
const STEP: f32 = 4.0;
/// Cells come this many metres before their plants can be seen, and go so many behind that.
const AHEAD: f32 = 12.0;
const BEHIND: f32 = 48.0;
/// So many pictures are drawn once everything has come.
const PICTURES: u8 = 3;

/// The plants around the camera.
#[derive(Resource, Default)]
pub struct Vegetation {
    opened: Option<Opened>,
    /// None for files that cannot be used. The renderer never gives a mesh back, so they stay.
    models: HashMap<String, Option<MeshId>>,
}

struct Opened {
    garden: Garden,
    land: Option<Land>,
    /// Of the plants, the kinds and the land.
    versions: (u64, u64, u64),
    kinds: Vec<Arc<PlantKind>>,
    workers: Workers,
    cells: HashMap<Key, Cell>,
    /// Models that a thread reads now.
    reading: HashSet<String>,
    /// Goes up with every change.
    stamp: u64,
    /// Where the camera was when somebody looked at the cells.
    from: Option<Position>,
    missing: usize,
    /// The renderer learns from a picture how much room it needs, so some more are drawn after
    /// the last cell has come.
    rests: u8,
    plants: usize,
}

#[derive(Default)]
struct Cell {
    many: Option<ManyId>,
    plants: usize,
    /// The change that is shown, that a thread works on, and that it should show.
    shown: u64,
    ordered: u64,
    wanted: u64,
}

impl Vegetation {
    /// Whether all plants that the camera can see are there.
    pub fn is_settled(&self) -> bool {
        let is_done = |own: &Opened| own.missing == 0 && own.reading.is_empty() && own.rests == 0;
        self.opened.as_ref().is_none_or(is_done)
    }

    /// How many plants are around the camera now.
    pub fn count(&self) -> usize {
        self.opened.as_ref().map_or(0, |own| own.plants)
    }

    fn close(&mut self, scene: &mut Scene) {
        let cells = self.opened.take().into_iter().flat_map(|own| own.cells);
        for many in cells.filter_map(|(_, cell)| cell.many) {
            scene.remove_many(many);
        }
    }
}

impl Opened {
    fn new(garden: &Garden, land: Option<&Land>) -> Self {
        let (plants, kinds) = garden.version();
        Self {
            workers: Workers::new(garden, land),
            versions: (plants, kinds, land.map_or(0, Land::version)),
            kinds: garden.kinds().iter().cloned().map(Arc::new).collect(),
            garden: garden.clone(),
            land: land.cloned(),
            cells: HashMap::new(),
            reading: HashSet::new(),
            stamp: 1,
            from: None,
            missing: usize::MAX,
            rests: PICTURES,
            plants: 0,
        }
    }

    fn take(&mut self, scene: &mut Scene, key: &Key) {
        if let Some(cell) = self.cells.remove(key) {
            self.plants -= cell.plants;
            if let Some(many) = cell.many {
                scene.remove_many(many);
            }
        }
    }

    /// Notes which cells do not show what is true any more.
    fn follow(&mut self, scene: &mut Scene) {
        let (plants, kinds) = self.garden.version();
        let land = self.land.as_ref().map_or(0, Land::version);
        let before = std::mem::replace(&mut self.versions, (plants, kinds, land));
        if before == self.versions {
            return;
        }
        self.stamp += 1;
        self.from = None;
        if before.1 != kinds {
            let new: Vec<_> = self.garden.kinds().iter().cloned().map(Arc::new).collect();
            let old = std::mem::take(&mut self.kinds);
            for old in old {
                let own = new.iter().find(|kind| kind.id == old.id);
                if own.is_some_and(|own| **own == *old) {
                    continue;
                }
                let is_other = own.is_none_or(|own| own.cell_size() != old.cell_size());
                let keys = self.cells.keys().filter(|(id, _)| *id == old.id);
                for key in keys.copied().collect::<Vec<_>>() {
                    if is_other {
                        self.take(scene, &key);
                    } else if let Some(cell) = self.cells.get_mut(&key) {
                        cell.wanted = self.stamp;
                    }
                }
            }
            self.kinds = new;
        }
        let mut changed: HashMap<u8, HashSet<CellId>> = HashMap::new();
        let sizes: HashSet<u8> = self.kinds.iter().map(|kind| kind.cell_size()).collect();
        if before.0 != plants {
            for size in &sizes {
                let new = self.garden.changes_since(before.0, *size);
                changed.entry(*size).or_default().extend(new);
            }
        }
        if let Some(land) = self.land.as_ref().filter(|_| before.2 != land) {
            let pages = land.changes_since(before.2);
            for (id, _) in pages.iter().filter(|(id, _)| id.level == 0) {
                // A page of land is as large as the largest cell.
                for size in &sizes {
                    let count = 1_i64 << (3 - size);
                    let own = changed.entry(*size).or_default();
                    own.extend((0..count).flat_map(|z| {
                        (0..count).map(move |x| CellId {
                            size: *size,
                            x: id.x * count + x,
                            z: id.z * count + z,
                        })
                    }));
                }
            }
        }
        for ((_, id), cell) in &mut self.cells {
            if changed.get(&id.size).is_some_and(|all| all.contains(id)) {
                cell.wanted = self.stamp;
            }
        }
    }

    /// Lets threads read models that nobody has yet. Returns whether a kind has all of its own.
    fn has_models(
        &mut self,
        kind: &PlantKind,
        models: &HashMap<String, Option<MeshId>>,
        folder: &std::path::Path,
    ) -> bool {
        let mut has_all = true;
        for name in &kind.models {
            if models.contains_key(name) {
                continue;
            }
            has_all = false;
            if self.reading.insert(name.clone()) {
                self.workers.order(vec![Order::Model {
                    name: name.clone(),
                    folder: folder.into(),
                }]);
            }
        }
        has_all
    }

    /// Looks which cells are needed around the camera.
    fn look(
        &mut self,
        scene: &mut Scene,
        eye: Position,
        models: &HashMap<String, Option<MeshId>>,
        folder: &std::path::Path,
    ) {
        for key in self.workers.forget_cells() {
            if let Some(cell) = self.cells.get_mut(&key) {
                cell.ordered = cell.shown;
            }
        }
        let kinds = self.kinds.clone();
        let mut orders = Vec::new();
        let middle = [
            (f64::from(eye.sector.x) + 0.5) * f64::from(SECTOR_SIZE) + f64::from(eye.local.x),
            (f64::from(eye.sector.z) + 0.5) * f64::from(SECTOR_SIZE) + f64::from(eye.local.z),
        ];
        // From the camera to the nearest place of a cell.
        let far = |id: CellId| {
            let side = f64::from(id.side());
            let along = |v: i64, i: usize| {
                let low = v as f64 * side - middle[i];
                low.max(-low - side).max(0.0)
            };
            along(id.x, 0).hypot(along(id.z, 1)) as f32
        };
        let reaches: HashMap<u8, (f32, u8)> = kinds
            .iter()
            .map(|kind| (kind.id, (kind.reach, kind.cell_size())))
            .collect();
        let is_gone = |(kind, id): &Key| {
            let own = reaches.get(kind);
            own.is_none_or(|(reach, size)| far(*id) > reach + BEHIND || id.size != *size)
        };
        let gone: Vec<_> = self
            .cells
            .keys()
            .filter(|key| is_gone(key))
            .copied()
            .collect();
        for key in gone {
            self.take(scene, &key);
        }
        for kind in &kinds {
            if kind.models.is_empty() || !self.has_models(kind, models, folder) {
                continue;
            }
            let size = kind.cell_size();
            let reach = kind.reach + AHEAD;
            let side = f64::from(CellId { size, x: 0, z: 0 }.side());
            let [xs, zs] = middle.map(|v| {
                let at = |v: f64| (v / side).floor() as i64;
                at(v - f64::from(reach))..=at(v + f64::from(reach))
            });
            for z in zs {
                for x in xs.clone() {
                    let id = CellId { size, x, z };
                    if far(id) <= reach {
                        let wanted = self.stamp;
                        let new = || Cell {
                            wanted,
                            ..Cell::default()
                        };
                        self.cells.entry((kind.id, id)).or_insert_with(new);
                    }
                }
            }
        }
        // Also those that are a little too far away by now, as they are still shown.
        for (key, cell) in &mut self.cells {
            if cell.ordered < cell.wanted
                && let Some(kind) = kinds.iter().find(|kind| kind.id == key.0)
            {
                let (key, stamp, kind) = (*key, self.stamp, Arc::clone(kind));
                cell.ordered = stamp;
                orders.push((far(key.1), Order::Cell { key, kind, stamp }));
            }
        }
        orders.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        self.workers
            .order(orders.into_iter().map(|(_, order)| order).collect());
        self.from = Some(eye);
    }

    /// Takes over what threads have done.
    fn receive(&mut self, scene: &mut Scene, models: &mut HashMap<String, Option<MeshId>>) {
        let mut count = 0;
        while count < PER_FRAME {
            let Some(done) = self.workers.receive() else {
                break;
            };
            match done {
                Done::Model { name, model } => {
                    let mesh = model.and_then(|model| scene.add_model(model));
                    let mesh = mesh
                        .inspect_err(|error| log::error!(file = name, "{error}"))
                        .ok();
                    self.reading.remove(&name);
                    models.insert(name, mesh);
                    self.set_reaches(scene, models);
                    self.from = None;
                }
                Done::Cell { key, stamp, plants } => {
                    let kind = self.kinds.iter().find(|kind| kind.id == key.0);
                    let (Some(cell), Some(kind)) = (self.cells.get_mut(&key), kind) else {
                        continue;
                    };
                    if stamp <= cell.shown {
                        continue;
                    }
                    let plants = plants.unwrap_or_else(|error| {
                        log::error!(kind = kind.name, %error, "cannot read plants");
                        Vec::new()
                    });
                    let own = kind.models.iter().map(|name| models.get(name).copied()?);
                    let own: Vec<Option<MeshId>> = own.collect();
                    let all: Vec<(MeshId, Affine3A)> = plants
                        .into_iter()
                        .filter_map(|plant| Some(((*own.get(plant.model)?)?, plant.matrix)))
                        .collect();
                    if let Some(old) = cell.many.take() {
                        scene.remove_many(old);
                    }
                    count += all.len() + cell.plants;
                    self.plants = self.plants + all.len() - cell.plants;
                    cell.plants = all.len();
                    cell.shown = stamp;
                    cell.many = (!all.is_empty()).then(|| scene.add_many(key.1.sector(), &all));
                }
            }
        }
        let is_missing = |cell: &&Cell| cell.shown < cell.wanted;
        self.missing = self.cells.values().filter(is_missing).count();
        self.rests = if self.missing > 0 || count > 0 {
            PICTURES
        } else {
            self.rests.saturating_sub(1)
        };
    }

    /// Tells the renderer how far each model can be seen. One that several kinds have goes on to
    /// the furthest.
    fn set_reaches(&self, scene: &mut Scene, models: &HashMap<String, Option<MeshId>>) {
        let mut reaches: HashMap<&str, f32> = HashMap::new();
        for kind in &self.kinds {
            for name in &kind.models {
                let reach = reaches.entry(name).or_default();
                *reach = reach.max(kind.reach);
            }
        }
        for (name, reach) in reaches {
            if let Some(Some(mesh)) = models.get(name) {
                scene.set_reach(*mesh, Some(reach));
            }
        }
    }
}

pub fn grow(world: &mut World) {
    // The size of the picture has no part in what is loaded.
    let eye = View::of_frame(world, [1, 1]).map(|view| view.position());
    let folder = world.get_resource::<Shown>().map(|s| s.folder().to_owned());
    let folder = folder.unwrap_or_default();
    if !world.contains_resource::<Scene>() {
        return;
    }
    world.resource_scope(|world, mut own: Mut<Vegetation>| {
        let own = &mut *own;
        let garden = world.resource::<ShownPlants>().garden.clone();
        let land = world.resource::<ShownLand>().land.clone();
        let mut scene = world.resource_mut::<Scene>();
        let is_same = match (&own.opened, &garden) {
            (Some(opened), Some(garden)) => {
                let is_same_land = match (&opened.land, &land) {
                    (Some(a), Some(b)) => a.is_same(b),
                    (None, None) => true,
                    _ => false,
                };
                is_same_land && opened.garden.is_same(garden)
            }
            (None, None) => true,
            _ => false,
        };
        if !is_same {
            own.close(&mut scene);
            own.opened = garden.map(|garden| Opened::new(&garden, land.as_ref()));
            if let Some(opened) = &own.opened {
                opened.set_reaches(&mut scene, &own.models);
            }
        }
        if let (Some(opened), Some(eye)) = (&mut own.opened, eye) {
            let kinds = opened.versions.1;
            opened.follow(&mut scene);
            if opened.versions.1 != kinds {
                opened.set_reaches(&mut scene, &own.models);
            }
            opened.receive(&mut scene, &mut own.models);
            let is_near = |from: Position| (eye - from).length() < STEP;
            if !opened.from.is_some_and(is_near) {
                opened.look(&mut scene, eye, &own.models, &folder);
                opened.missing = opened.missing.max(usize::from(opened.is_waiting()));
            }
        }
        let is_unfinished = !own.is_settled();
        world
            .resource_mut::<Unfinished>()
            .set("vegetation", is_unfinished);
    });
}

impl Opened {
    fn is_waiting(&self) -> bool {
        self.cells.values().any(|cell| cell.shown < cell.wanted)
    }
}
