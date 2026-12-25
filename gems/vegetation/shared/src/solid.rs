//! Trunks and rocks that things run into.

use std::collections::HashMap;
use std::io::Result;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use ae_gem_physics::{Body, Collider, Shape, Simulate, Velocity};
use ae_gem_terrain::{Land, ShownLand, follow_land};
use astra_engine::prelude::*;

use crate::{
    CellId, Garden, Grower, Placed, PlantKind, ShownPlants, add_plants_part, follow_plants,
};

/// Plants are solid this far around a body, in metres, and further ahead of fast ones.
const NEAR: f32 = 8.0;
/// They are found this many seconds before a body can be there.
const AHEAD: f32 = 1.0;
/// Bodies closer than this to plants that are not there yet have to wait for them.
const CLOSE: f32 = 1.0;
/// Ticks between two looks at the bodies that lie still.
const LOOK: u64 = 60;
/// Ticks after which plants that nobody needed go away.
const KEEP: u64 = 10 * LOOK;

/// Makes plants solid around everything with a [`Body`], for servers and clients. Add the gem of
/// `ae-gem-physics` too.
///
/// Only kinds with a [`solid`](PlantKind::solid) trunk count. Each trunk near a body is an upright
/// cylinder on an entity with [`SolidPlant`]. Rays only meet those that are there by now.
#[derive(Clone, Debug, Default)]
pub struct SolidPlantsGem {
    /// The plants. Without any, they are those of the scene, from its part [`PLANTS`](crate::PLANTS).
    pub garden: Option<Garden>,
}

impl Gem for SolidPlantsGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        add_plants_part(app);
        ae_gem_terrain::add_land_part(app);
        if let Some(garden) = &self.garden {
            app.insert_resource(ShownPlants {
                garden: Some(garden.clone()),
                entity: None,
            });
        }
        app.init_resource::<Solid>().add_systems(
            FixedUpdate,
            (follow_land, follow_plants, harden)
                .chain()
                .before(Simulate),
        );
    }
}

/// On the entities with the [`Collider`]s of plants, so that a game knows what was hit.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SolidPlant {
    /// The [`id`](PlantKind::id) of its kind.
    pub kind: u8,
}

/// The trunks of a cell, in its sector.
type Trunks = Vec<(u8, Shape, Transform)>;
type Found = (CellId, u64, Result<Trunks>);

#[derive(Resource, Default)]
struct Solid(Option<Opened>);

struct Opened {
    garden: Garden,
    land: Option<Land>,
    /// Of the plants, the kinds and the land.
    versions: (u64, u64, u64),
    kinds: Arc<Vec<PlantKind>>,
    /// How far the thickest trunk reaches out of its cell.
    thick: f32,
    grower: Grower,
    cells: HashMap<CellId, Cell>,
    orders: Sender<(CellId, u64, Arc<Vec<PlantKind>>)>,
    ready: Mutex<Receiver<Found>>,
    needed: Vec<(CellId, bool)>,
    /// Goes up with every change.
    stamp: u64,
    tick: u64,
}

#[derive(Default)]
struct Cell {
    trunks: Vec<Entity>,
    /// The change that is there, and the one that the thread works on.
    shown: u64,
    ordered: u64,
    wanted: u64,
    /// The last tick in which it was needed.
    used: u64,
}

fn is_solid(kind: &&PlantKind) -> bool {
    kind.solid > 0.0
}

fn trunks(grower: &mut Grower, kinds: &[PlantKind], id: CellId) -> Result<Trunks> {
    let mut all = Vec::new();
    for kind in kinds.iter().filter(is_solid) {
        let trunk = |plant: Placed| {
            let (size, turn, place) = plant.matrix.to_scale_rotation_translation();
            let height = kind.tall * size.y;
            let shape = Shape::Cylinder {
                radius: kind.solid * size.x,
                height,
            };
            let mut at = Transform::at(place + turn * Vec3::Y * height / 2.0);
            at.rotation = turn;
            (kind.id, shape, at)
        };
        all.extend(grower.cell(kind, id)?.into_iter().map(trunk));
    }
    Ok(all)
}

impl Opened {
    fn new(garden: &Garden, land: Option<&Land>) -> Self {
        let (orders, ordered) = channel::<(CellId, u64, Arc<Vec<PlantKind>>)>();
        let (sender, ready) = channel();
        let mut own = Grower::new(garden.clone(), land.cloned());
        let work = move || {
            // It ends with the application, which has the other ends.
            for (id, stamp, kinds) in ordered {
                let found = trunks(&mut own, &kinds, id);
                if sender.send((id, stamp, found)).is_err() {
                    break;
                }
            }
        };
        let thread = std::thread::Builder::new().name("solid plants".into());
        // Without it, bodies wait for plants once they are close.
        _ = thread.spawn(work);
        let mut new = Self {
            garden: garden.clone(),
            land: land.cloned(),
            versions: Default::default(),
            kinds: garden.kinds(),
            thick: 0.0,
            grower: Grower::new(garden.clone(), land.cloned()),
            cells: HashMap::new(),
            orders,
            ready: Mutex::new(ready),
            needed: Vec::new(),
            stamp: 1,
            tick: 0,
        };
        new.versions = new.now();
        new.measure();
        new
    }

    fn now(&self) -> (u64, u64, u64) {
        let (plants, kinds) = self.garden.version();
        (plants, kinds, self.land.as_ref().map_or(0, Land::version))
    }

    fn measure(&mut self) {
        let all = self.kinds.iter().filter(is_solid);
        self.thick = all.map(|k| k.solid * k.size[1]).fold(0.0, f32::max);
    }

    /// Notes which cells are not true any more. They stay until the new trunks are there.
    fn follow(&mut self) {
        let now = self.now();
        let before = std::mem::replace(&mut self.versions, now);
        if before == now {
            return;
        }
        self.stamp += 1;
        if before.1 != now.1 {
            self.kinds = self.garden.kinds();
            self.measure();
            for cell in self.cells.values_mut() {
                cell.wanted = self.stamp;
            }
        }
        for id in self.garden.changes_since(before.0, 0) {
            if let Some(cell) = self.cells.get_mut(&id) {
                cell.wanted = self.stamp;
            }
        }
        if before.2 != now.2
            && let Some(land) = &self.land
        {
            // A page of 256 m has eight cells along each side.
            let pages = land.changes_since(before.2);
            let is_in = |id: &CellId| {
                let page = [id.x, id.z].map(|v| v.div_euclid(8));
                pages
                    .iter()
                    .any(|(p, _)| p.level == 0 && [p.x, p.z] == page)
            };
            for (id, cell) in &mut self.cells {
                if is_in(id) {
                    cell.wanted = self.stamp;
                }
            }
        }
    }

    /// Notes the cells around a body.
    fn need(&mut self, at: Position, velocity: Vec3, delta: f32) {
        /// At most so many along a side, for bodies that are absurdly fast.
        const MOST: i64 = 12;
        let flat = velocity.with_y(0.0);
        if !flat.is_finite() || !at.local.is_finite() {
            return;
        }
        let mut around = |way: Vec3, r: f32, is_close: bool| {
            let r = Vec3::new(r, 0.0, r);
            let low = CellId::at(at + (way.min(Vec3::ZERO) - r), 0);
            let high = CellId::at(at + (way.max(Vec3::ZERO) + r), 0);
            for z in low.z..=high.z.min(low.z + MOST) {
                for x in low.x..=high.x.min(low.x + MOST) {
                    let new = (CellId { size: 0, x, z }, is_close);
                    // Most bodies are where the last one was.
                    if self.needed.last() != Some(&new) {
                        self.needed.push(new);
                    }
                }
            }
        };
        around(flat * AHEAD, NEAR + self.thick, false);
        around(flat * delta * 2.0, CLOSE + self.thick, true);
    }

    fn place(&mut self, (id, stamp, found): Found, commands: &mut Commands) {
        let Some(cell) = self.cells.get_mut(&id).filter(|cell| cell.shown < stamp) else {
            return;
        };
        cell.shown = stamp;
        for old in cell.trunks.drain(..) {
            commands.entity(old).try_despawn();
        }
        let found = found.unwrap_or_else(|error| {
            log::error!(?id, %error, "cannot read plants, so nothing runs into them");
            Vec::new()
        });
        let new = found.into_iter().map(|(kind, shape, at)| {
            let trunk = (SolidPlant { kind }, Collider::new(shape), id.sector(), at);
            commands.spawn(trunk).id()
        });
        cell.trunks = new.collect();
    }
}

type Moved = (With<Body>, Changed<Transform>);
type At = (
    &'static Sector,
    &'static Transform,
    Option<&'static Velocity>,
);

/// Puts trunks around everything that moves.
fn harden(
    mut solid: ResMut<Solid>,
    (plants, land): (Res<ShownPlants>, Res<ShownLand>),
    moved: Query<At, Moved>,
    all: Query<At, With<Body>>,
    time: Res<TickTime>,
    mut commands: Commands,
) {
    let land = land.land.as_ref();
    let is_same = match (&solid.0, &plants.garden) {
        (Some(own), Some(garden)) => {
            own.garden.is_same(garden)
                && match (&own.land, land) {
                    (Some(a), Some(b)) => a.is_same(b),
                    (None, None) => true,
                    _ => false,
                }
        }
        (None, None) => true,
        _ => false,
    };
    if !is_same {
        let old = solid.0.take().into_iter().flat_map(|old| old.cells);
        for entity in old.flat_map(|(_, cell)| cell.trunks) {
            commands.entity(entity).try_despawn();
        }
        let garden = plants.garden.as_ref();
        solid.0 = garden.map(|garden| Opened::new(garden, land));
    }
    let Some(solid) = &mut solid.0 else { return };
    solid.follow();
    if solid.thick <= 0.0 && solid.cells.is_empty() {
        return;
    }
    solid.tick += 1;
    let is_look = solid.tick.is_multiple_of(LOOK);
    let delta = time.delta.as_secs_f32();
    let mut need = |(sector, transform, velocity): (&Sector, &Transform, Option<&Velocity>)| {
        let at = Position::new(*sector, transform.translation);
        solid.need(at, velocity.map_or(Vec3::ZERO, |v| v.linear), delta);
    };
    if is_look {
        all.iter().for_each(&mut need);
    } else {
        moved.iter().for_each(&mut need);
    }

    loop {
        let ready = solid.ready.get_mut();
        let ready = ready.unwrap_or_else(PoisonError::into_inner).try_recv();
        let Ok(found) = ready else { break };
        solid.place(found, &mut commands);
    }

    let mut needed = std::mem::take(&mut solid.needed);
    needed.sort_unstable();
    needed.dedup();
    let (tick, stamp) = (solid.tick, solid.stamp);
    for (id, is_close) in needed.drain(..) {
        let cell = solid.cells.entry(id).or_insert_with(|| Cell {
            wanted: stamp,
            ..Cell::default()
        });
        cell.used = tick;
        if cell.shown >= cell.wanted {
            continue;
        }
        if is_close && cell.shown == 0 {
            let found = trunks(&mut solid.grower, &solid.kinds, id);
            solid.place((id, stamp, found), &mut commands);
        } else if cell.ordered < cell.wanted {
            cell.ordered = stamp;
            _ = solid.orders.send((id, stamp, Arc::clone(&solid.kinds)));
        }
    }
    solid.needed = needed;

    if is_look {
        let oldest = tick.saturating_sub(KEEP);
        solid.cells.retain(|_, cell| {
            let stays = cell.used >= oldest;
            if !stays {
                for entity in cell.trunks.drain(..) {
                    commands.entity(entity).try_despawn();
                }
            }
            stays
        });
    }
}
