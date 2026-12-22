//! Several worlds that are parts of one map.
//!
//! In every tick, each region publishes what is near its neighbours, as it is sent to
//! clients. The neighbours keep the newest of these pictures beside their own entities, so
//! that their players see over the border. It is always complete, so nothing can get out of
//! step, and one that is missed does no harm. They are no entities there, so no rule finds
//! them.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};

use ae_gem_net::{PlayerId, WorldId};
use astra_engine::prelude::*;
use astra_engine::world::Position;

use crate::crossing::Traveller;
use crate::grid::{Point, STEPS, Spot};
use crate::registry::Registry;

/// A rectangle of a map, seen from above. Begin with [`EVERYWHERE`](Self::EVERYWHERE) and cut
/// it into pieces, so that there are no gaps.
///
/// ```
/// # use ae_gem_replication::Area;
/// # use astra_engine::prelude::*;
/// # use astra_engine::world::Position;
/// let middle = Position::default();
/// let (west, east) = Area::EVERYWHERE.cut_x(middle);
/// let (north_west, south_west) = west.cut_z(middle);
/// assert!(east.contains(middle) && !west.contains(middle));
/// # let _ = (north_west, south_west);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    from: Point,
    /// Not part of it.
    to: Point,
}

/// Further than any sector.
const FAR: i64 = 1 << 60;

impl Area {
    /// All of the map.
    pub const EVERYWHERE: Self = Self {
        from: Point { x: -FAR, z: -FAR },
        to: Point { x: FAR, z: FAR },
    };

    /// What has a smaller x than this place, and the rest.
    pub fn cut_x(self, at: Position) -> (Self, Self) {
        let x = Point::from(at).x.clamp(self.from.x, self.to.x);
        let (mut left, mut right) = (self, self);
        (left.to.x, right.from.x) = (x, x);
        (left, right)
    }

    /// What has a smaller z than this place, and the rest.
    pub fn cut_z(self, at: Position) -> (Self, Self) {
        let z = Point::from(at).z.clamp(self.from.z, self.to.z);
        let (mut left, mut right) = (self, self);
        (left.to.z, right.from.z) = (z, z);
        (left, right)
    }

    /// Whether a place is in it. Height does not count.
    pub fn contains(&self, at: Position) -> bool {
        self.distance(at.into()) == 0.0
    }

    /// Metres from a place to the nearest part of it, and 0 inside.
    pub(crate) fn distance(&self, at: Point) -> f32 {
        let beyond = |at: i64, from: i64, to: i64| (from - at).max(at - (to - 1)).max(0) as f32;
        let x = beyond(at.x, self.from.x, self.to.x) / STEPS;
        let z = beyond(at.z, self.from.z, self.to.z) / STEPS;
        x.hypot(z)
    }
}

/// A map whose regions are worlds of the same [`Worlds`](ae_gem_net::Worlds). Each gets a
/// [`Region`] when it is built.
#[derive(Clone)]
pub struct Map(Arc<Shared>);

struct Shared {
    sight: f32,
    margin: f32,
    /// What the first region replicates. The others have to do the same.
    kinds: OnceLock<Vec<(&'static str, u32)>>,
    next_name: AtomicU32,
    regions: Mutex<Vec<Entry>>,
}

struct Entry {
    world: WorldId,
    area: Area,
    picture: Arc<Picture>,
    arrivals: Vec<Traveller>,
}

/// What a region has near its neighbours.
#[derive(Default)]
pub struct Picture {
    /// Of the region that made it.
    pub tick: u32,
    pub records: Vec<Record>,
    pub bytes: Vec<u8>,
    /// For each record and kind, the end of its part.
    pub ends: Vec<u32>,
}

pub struct Record {
    pub spot: Spot,
    pub moves: u32,
    pub owner: Option<PlayerId>,
    pub allies: u64,
    pub present: u64,
    /// Where its bytes begin.
    pub start: u32,
}

/// Names that no other region of the map gives.
const NAMES: u32 = 4096;

impl Map {
    /// `sight` is the largest radius of a [`Viewpoint`](crate::Viewpoint) on this map, in
    /// metres. A region should be several times as wide, because everything so near to a
    /// border is known on both sides.
    pub fn new(sight: f32) -> Self {
        Self(Arc::new(Shared {
            sight,
            margin: 8.0,
            kinds: OnceLock::new(),
            next_name: AtomicU32::new(1),
            regions: Mutex::new(Vec::new()),
        }))
    }

    fn regions(&self) -> MutexGuard<'_, Vec<Entry>> {
        self.0.regions.lock().expect("no panic while held")
    }

    /// Metres to a neighbour from which on it has to know about something.
    fn band(&self) -> f32 {
        // Entities stay in sight a tenth longer, and someone crosses only behind the border.
        self.0.sight * 1.1 + 2.0 * self.0.margin
    }
}

/// Makes this world a region of a map. Needs a world of [`Worlds`](ae_gem_net::Worlds).
///
/// Players see over the border. Their characters go to the neighbour when they are 8 m
/// behind it, and so do entities with [`Roams`]. Nobody notices, but a few things are
/// up to the game:
///
/// - Rules only find the entities of their own region. So nothing can hit, push or take what
///   is on the other side.
/// - What blocks characters near a border has to be there in both regions.
/// - An entity without a place, such as the score, belongs into one region only. Everyone on
///   the map sees it.
/// - All regions replicate the same components and have the same tick rate.
#[derive(Resource)]
pub struct Region {
    map: Map,
    area: Area,
    world: Option<WorldId>,
    names: std::ops::Range<u32>,
}

impl Region {
    /// A part of a map. Those of one map must not overlap.
    pub fn new(map: &Map, area: Area) -> Self {
        Self {
            map: map.clone(),
            area,
            world: None,
            names: 0..0,
        }
    }

    /// The part of the map that it has.
    pub fn area(&self) -> Area {
        self.area
    }

    /// Makes it known to the others, once.
    pub(crate) fn join(&mut self, world: WorldId, registry: &Registry) {
        if self.world.is_some() {
            return;
        }
        let kinds = registry.kinds.iter().map(|kind| (kind.name, kind.version));
        let kinds: Vec<_> = kinds.collect();
        let first = self.map.0.kinds.get_or_init(|| kinds.clone());
        assert_eq!(*first, kinds, "all regions of a map replicate the same");
        self.world = Some(world);
        self.map.regions().push(Entry {
            world,
            area: self.area,
            picture: Arc::default(),
            arrivals: Vec::new(),
        });
    }

    /// A name for an entity. It keeps it in all regions.
    pub(crate) fn name(&mut self) -> u32 {
        self.names.next().unwrap_or_else(|| {
            let next = &self.map.0.next_name;
            let first = next.fetch_add(NAMES, Ordering::Relaxed);
            assert!(first < u32::MAX - 2 * NAMES, "the map has run out of names");
            self.names = first + 1..first + NAMES;
            first
        })
    }

    /// The areas of the others.
    pub(crate) fn neighbours(&self) -> Vec<Area> {
        let regions = self.map.regions();
        let others = regions.iter().filter(|it| Some(it.world) != self.world);
        others.map(|it| it.area).collect()
    }

    /// Whether one of these has to know what is at this place.
    pub(crate) fn is_near(&self, areas: &[Area], spot: &Spot) -> bool {
        let band = self.map.band();
        !areas.is_empty()
            && (!spot.has_place || areas.iter().any(|area| area.distance(spot.at) <= band))
    }

    /// Whether this region has to know what is at a place in another one.
    pub(crate) fn sees(&self, spot: &Spot) -> bool {
        !spot.has_place || self.area.distance(spot.at) <= self.map.band()
    }

    pub(crate) fn publish(&self, picture: Picture) {
        let mut regions = self.map.regions();
        if let Some(entry) = regions.iter_mut().find(|it| Some(it.world) == self.world) {
            entry.picture = Arc::new(picture);
        }
    }

    pub(crate) fn pictures(&self) -> Vec<(WorldId, Arc<Picture>)> {
        let regions = self.map.regions();
        let others = regions.iter().filter(|it| Some(it.world) != self.world);
        others.map(|it| (it.world, it.picture.clone())).collect()
    }

    /// The region into which something at this place has to go, if it is far enough behind
    /// the border.
    pub(crate) fn next(&self, at: Position) -> Option<WorldId> {
        let at = Point::from(at);
        if self.area.distance(at) <= self.map.0.margin {
            return None;
        }
        let regions = self.map.regions();
        let next = regions.iter().find(|it| it.area.distance(at) == 0.0)?;
        (Some(next.world) != self.world).then_some(next.world)
    }

    /// Gives an entity to another region. If that has just closed, it comes back.
    pub(crate) fn post(&self, to: WorldId, traveller: Traveller) {
        let mut regions = self.map.regions();
        let has = |world| regions.iter().position(|it| Some(it.world) == world);
        if let Some(i) = has(Some(to)).or_else(|| has(self.world)) {
            regions[i].arrivals.push(traveller);
        }
    }

    pub(crate) fn arrivals(&self) -> Vec<Traveller> {
        let mut regions = self.map.regions();
        let own = regions.iter_mut().find(|it| Some(it.world) == self.world);
        own.map_or(Vec::new(), |it| std::mem::take(&mut it.arrivals))
    }
}

/// Also when the world has panicked: the others stop to show what it had.
impl Drop for Region {
    fn drop(&mut self) {
        if let Ok(mut regions) = self.map.0.regions.lock() {
            regions.retain(|it| Some(it.world) != self.world);
        }
    }
}

/// An entity with this goes over borders by itself, with what is replicated and what
/// [`crosses`](crate::Replicate::crosses). Without it, it stays in the care of its region
/// wherever it goes, and is not seen far behind the border.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Roams;

/// Where the entities of a world and of its neighbours are in its list, by name.
pub type Places = HashMap<u32, u32>;
