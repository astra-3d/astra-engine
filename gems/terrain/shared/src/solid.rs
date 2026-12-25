//! Land that things fall on and walk over.

use std::collections::HashMap;
use std::io::Result;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};

use ae_gem_physics::{Body, Collider, Heights, Shape, Simulate, Velocity};
use astra_engine::prelude::*;

use crate::page::{HEIGHT_SIDE, SECTOR_LEVEL};
use crate::{Land, Page, PageId, SPACING, Scale, ShownLand, add_land_part, follow_land};

/// Land is solid this far around a body, in metres, and further ahead of fast ones.
const NEAR: f32 = 16.0;
/// It is read this many seconds before a body can be there.
const AHEAD: f32 = 1.0;
/// Bodies closer than this to land that is not there yet have to wait for the disk.
const CLOSE: f32 = 2.0;
/// Ticks between two looks at the bodies that lie still.
const LOOK: u64 = 60;
/// Ticks after which land that nobody needed goes away.
const KEEP: u64 = 10 * LOOK;

/// Makes land solid around everything with a [`Body`], for servers and clients. Add the gem of
/// `ae-gem-physics` too.
///
/// Things meet the triangles of level 0, which are those that are drawn close by. Pages of 256 m
/// are read ahead by a thread. A body that appears where there is no solid land yet waits for the
/// disk, usually less than a millisecond, and never falls through.
///
/// Outside of the land there is nothing to stand on. Rays only meet land that is solid by now;
/// for far ones there is [`Relief::cast`](crate::Relief::cast).
#[derive(Clone, Debug)]
pub struct SolidLandGem {
    /// The land. Without one, it is that of the scene, from its part [`LAND`](crate::LAND).
    pub land: Option<Land>,
    /// How much it holds on to what slides over it.
    pub friction: f32,
}

impl SolidLandGem {
    /// Land with ordinary friction.
    pub fn new(land: Land) -> Self {
        Self {
            land: Some(land),
            ..Self::default()
        }
    }
}

impl Default for SolidLandGem {
    fn default() -> Self {
        Self {
            land: None,
            friction: 0.7,
        }
    }
}

impl Gem for SolidLandGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        add_land_part(app);
        if let Some(land) = &self.land {
            app.insert_resource(ShownLand {
                land: Some(land.clone()),
                entity: None,
            });
        }
        app.insert_resource(Friction(self.friction))
            .init_resource::<Solid>()
            .add_systems(FixedUpdate, (follow_land, harden).chain().before(Simulate));
    }
}

/// On the entities with the [`Collider`]s of land, so that a game knows what was hit.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SolidPage(pub PageId);

type Read = (PageId, Result<Arc<Heights>>);

#[derive(Resource)]
struct Friction(f32);

#[derive(Resource, Default)]
struct Solid(Option<Opened>);

struct Opened {
    land: Land,
    /// The changes that are in it.
    version: u64,
    friction: f32,
    pages: HashMap<PageId, Entry>,
    orders: Sender<PageId>,
    ready: Mutex<Receiver<Read>>,
    /// Pages that bodies need now, and whether at once.
    needed: Vec<(PageId, bool)>,
    tick: u64,
}

struct Entry {
    /// Nothing while it is read, or if it cannot be.
    entity: Option<Entity>,
    has_failed: bool,
    /// The last tick in which it was needed.
    used: u64,
}

fn read(land: &Land, id: PageId) -> Result<Arc<Heights>> {
    Ok(solid(&land.read(id)?, land.scale()))
}

fn solid(page: &Page, scale: Scale) -> Arc<Heights> {
    Arc::new(Heights {
        count: [HEIGHT_SIDE; 2],
        spacing: SPACING,
        heights: page.heights.iter().map(|n| scale.metres(*n)).collect(),
        holes: (0..page.heights.len())
            .filter(|i| page.is_hole(*i))
            .collect(),
    })
}

impl Opened {
    fn new(land: &Land, friction: f32) -> Self {
        let (orders, ordered) = channel::<PageId>();
        let (sender, ready) = channel();
        let own = land.clone();
        std::thread::Builder::new()
            .name("solid land".into())
            .spawn(move || {
                // It ends with the application, which has the other ends.
                for id in ordered {
                    if sender.send((id, read(&own, id))).is_err() {
                        break;
                    }
                }
            })
            .expect("the system can start a thread");
        Self {
            version: land.version(),
            land: land.clone(),
            friction,
            pages: HashMap::new(),
            orders,
            ready: Mutex::new(ready),
            needed: Vec::new(),
            tick: 0,
        }
    }

    /// Notes the pages around a body.
    fn need(&mut self, at: Position, velocity: Vec3, delta: f32) {
        let flat = velocity.with_y(0.0);
        if !flat.is_finite() || !at.local.is_finite() {
            return;
        }
        let mut around = |from: Vec3, to: Vec3, is_close: bool| {
            let low = PageId::at(at + from, 0);
            let high = PageId::at(at + to, 0);
            for z in low.z..=high.z.min(low.z + 8) {
                for x in low.x..=high.x.min(low.x + 8) {
                    let new = (PageId { level: 0, x, z }, is_close);
                    // Most bodies are where the last one was.
                    if self.needed.last() != Some(&new) {
                        self.needed.push(new);
                    }
                }
            }
        };
        let square = |way: Vec3, r: f32| {
            let r = Vec3::new(r, 0.0, r);
            (way.min(Vec3::ZERO) - r, way.max(Vec3::ZERO) + r)
        };
        let (from, to) = square(flat * AHEAD, NEAR);
        around(from, to, false);
        let (from, to) = square(flat * delta * 2.0, CLOSE);
        around(from, to, true);
    }

    fn place(&mut self, id: PageId, page: Result<Arc<Heights>>, commands: &mut Commands) {
        let Some(entry) = self.pages.get_mut(&id) else {
            return;
        };
        if entry.entity.is_some() || entry.has_failed {
            return;
        }
        match page {
            Ok(heights) => {
                let side = |v: i64| (v >> SECTOR_LEVEL) as i32;
                let sector = Sector::new(side(id.x), side(id.z));
                let half = id.size() / 2.0;
                let middle = id.corner_from(sector) + Vec3::new(half, 0.0, half);
                let collider = ground(heights, self.friction);
                let all = (SolidPage(id), collider, sector, Transform::at(middle));
                entry.entity = Some(commands.spawn(all).id());
            }
            Err(error) => {
                log::error!(?id, %error, "cannot read land, so nothing can stand on it");
                entry.has_failed = true;
            }
        }
    }
}

fn ground(heights: Arc<Heights>, friction: f32) -> Collider {
    let mut collider = Collider::new(Shape::Ground(heights));
    collider.friction = friction;
    collider
}

type Moved = (With<Body>, Changed<Transform>);
type At = (
    &'static Sector,
    &'static Transform,
    Option<&'static Velocity>,
);

/// Puts solid land under everything that moves.
fn harden(
    mut solid: ResMut<Solid>,
    shown: Res<ShownLand>,
    friction: Res<Friction>,
    moved: Query<At, Moved>,
    all: Query<At, With<Body>>,
    time: Res<TickTime>,
    mut commands: Commands,
) {
    if shown.is_other(solid.0.as_ref().map(|s| &s.land)) {
        let old = solid.0.take().map(|old| old.pages);
        for entity in old
            .iter()
            .flat_map(HashMap::values)
            .filter_map(|e| e.entity)
        {
            commands.entity(entity).try_despawn();
        }
        let land = shown.land.as_ref();
        solid.0 = land.map(|land| Opened::new(land, friction.0));
    }
    let Some(solid) = &mut solid.0 else { return };
    if solid.version != solid.land.version() {
        let version = solid.land.version();
        for (id, page) in solid.land.changes_since(solid.version) {
            if let Some(entity) = solid.pages.get(&id).and_then(|entry| entry.entity) {
                let heights = self::solid(&page, solid.land.scale());
                commands
                    .entity(entity)
                    .insert(ground(heights, solid.friction));
            }
        }
        solid.version = version;
    }
    solid.tick += 1;
    let is_look = solid.tick.is_multiple_of(LOOK);
    let delta = time.delta.as_secs_f32();
    let mut need = |(sector, transform, velocity): (&Sector, &Transform, Option<&Velocity>)| {
        let at = Position {
            sector: *sector,
            local: transform.translation,
        };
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
        let Ok((id, page)) = ready else { break };
        solid.place(id, page, &mut commands);
    }

    let mut needed = std::mem::take(&mut solid.needed);
    needed.sort_unstable();
    needed.dedup();
    for (id, is_close) in needed.drain(..) {
        let is_known = solid.pages.contains_key(&id);
        if !solid.land.contains(id) {
            // Somebody may have taken it away.
            let gone = solid.pages.remove(&id).and_then(|entry| entry.entity);
            if let Some(entity) = gone {
                commands.entity(entity).try_despawn();
            }
            continue;
        }
        let entry = solid.pages.entry(id).or_insert(Entry {
            entity: None,
            has_failed: false,
            used: 0,
        });
        entry.used = solid.tick;
        if entry.entity.is_some() || entry.has_failed {
            continue;
        }
        if is_close {
            let page = read(&solid.land, id);
            solid.place(id, page, &mut commands);
        } else if !is_known {
            // Without its thread, bodies wait for the disk once they are close.
            _ = solid.orders.send(id);
        }
    }
    solid.needed = needed;

    if is_look {
        let oldest = solid.tick.saturating_sub(KEEP);
        solid.pages.retain(|_, entry| {
            let stays = entry.used >= oldest;
            if let Some(entity) = entry.entity.filter(|_| !stays)
                && let Ok(mut entity) = commands.get_entity(entity)
            {
                entity.despawn();
            }
            stays
        });
    }
}
