//! What a level says about its ground: where one can jump or climb, and where it is dangerous.

use std::collections::BTreeMap;

use ae_gem_physics::Character;
use astra_engine::prelude::*;

use crate::tile::{HOP, Size, TileId};
use crate::watch::forget;
use crate::{Paths, Trip};

/// Marks that move are looked at again after this many ticks.
const REST: u64 = 12;

/// How one gets through a [`Passage`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum How {
    /// With a jump, up, down or over a gap.
    #[default]
    Jump,
    /// Over an edge, and then it falls.
    Drop,
    /// Straight up or down, on a ladder or a wall, and then over the edge.
    Climb,
    /// Through something that has to open first. Whoever comes says [`Wanted`] to it, and waits
    /// until nothing is in the way.
    Door,
    /// On something that moves, such as a lift or a ferry. Whoever comes says [`Wanted`] to it,
    /// gets on when it is there, and gets off at the other end.
    Lift,
}

/// A way that is not simply walked. It begins at the feet of its entity.
///
/// ```
/// use ae_gem_navigation::{How, Passage};
/// use astra_engine::prelude::*;
///
/// // Up a ladder of 4 m. Its end is on the roof, not at the edge.
/// let ladder = Passage::new(How::Climb, Vec3::new(1.0, 4.0, 0.0));
/// // Down from a wall, but not up again.
/// let ledge = Passage { is_both: false, ..Passage::new(How::Drop, Vec3::new(1.5, -3.0, 0.0)) };
/// ```
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Passage {
    /// How one gets through.
    pub how: How,
    /// Where it ends, seen from the entity and turned with it.
    pub to: Vec3,
    /// One can go back too. Nobody falls up, so that does not matter for [`How::Drop`].
    pub is_both: bool,
    /// Nobody takes it as long as it is not open. For something that is locked or broken.
    pub is_open: bool,
    /// How much longer it seems than it is, in metres. With more, other ways are taken first.
    pub cost: f32,
    /// The door or the lift. Without one, the entity itself is asked.
    pub object: Option<Entity>,
}

impl Passage {
    /// An open one, for both ways.
    pub fn new(how: How, to: Vec3) -> Self {
        Self {
            how,
            to,
            is_both: true,
            is_open: true,
            cost: 0.0,
            object: None,
        }
    }
}

/// A box in which one goes less gladly, or not at all: mud, fire, a street, a camp of enemies.
///
/// Only move it now and then, as the ground in it is measured again each time.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Area {
    /// Its size. The feet have to be in it.
    pub size: Vec3,
    /// How much longer a metre in it seems: with 3, one goes up to three times as far around it.
    pub cost: f32,
    /// Nobody goes in. Whoever is in it leaves.
    pub is_closed: bool,
}

impl Area {
    /// One in which every metre seems longer.
    pub fn slow(size: Vec3, cost: f32) -> Self {
        Self {
            size,
            cost,
            is_closed: false,
        }
    }

    /// One that nobody enters.
    pub fn closed(size: Vec3) -> Self {
        Self {
            size,
            cost: 1.0,
            is_closed: true,
        }
    }
}

/// What somebody can do on the way. Without it, everything that is marked with a [`Passage`].
///
/// ```
/// use ae_gem_navigation::Traveller;
///
/// // Jumps over gaps of 3 m and onto things of 1.2 m, and drops down 4 m, all without marks.
/// let nimble = Traveller { far: 3.0, high: 1.2, deep: 4.0, ..Traveller::default() };
/// ```
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Traveller {
    /// It takes passages for a [`How::Jump`] and a [`How::Drop`].
    pub jumps: bool,
    /// It climbs.
    pub climbs: bool,
    /// It can open doors.
    pub opens: bool,
    /// It takes lifts.
    pub rides: bool,
    /// It goes around an [`Area`] that costs more. Nobody goes into a closed one.
    pub is_careful: bool,
    /// How far it jumps where no [`Passage`] is, in metres, up to 6: over gaps, low walls and onto
    /// things. With 0 it needs marks. It has to be able to jump.
    pub far: f32,
    /// How much higher the ground can be to which it jumps, or what it jumps over, in metres.
    pub high: f32,
    /// How deep it drops down where no passage is, in metres.
    pub deep: f32,
}

impl Default for Traveller {
    fn default() -> Self {
        Self {
            jumps: true,
            climbs: true,
            opens: true,
            rides: true,
            is_careful: true,
            far: 0.0,
            high: 1.0,
            deep: 0.0,
        }
    }
}

pub(crate) const CAREFUL: u8 = 16;

impl How {
    fn bit(self) -> u8 {
        match self {
            Self::Jump | Self::Drop => 1,
            Self::Climb => 2,
            Self::Door => 4,
            Self::Lift => 8,
        }
    }
}

impl Traveller {
    /// How far, high and deep it goes by itself, in decimetres.
    pub(crate) fn leap(self) -> [u8; 3] {
        let round = |v: f32, most: f32| (v.clamp(0.0, most) * 10.0).round() as u8;
        let far = round(self.far, 6.0);
        let deep = round(self.deep, 25.0);
        if !self.jumps || far == 0 && deep == 0 {
            return [0; 3];
        }
        [far, round(self.high, 6.0), deep]
    }

    pub(crate) fn bits(self) -> u8 {
        let bit = |is_on: bool, bit| if is_on { bit } else { 0 };
        bit(self.jumps, How::Jump.bit())
            | bit(self.climbs, How::Climb.bit())
            | bit(self.opens, How::Door.bit())
            | bit(self.rides, How::Lift.bit())
            | bit(self.is_careful, CAREFUL)
    }
}

/// Said to a door or a lift by somebody who comes, once in a second as long as it waits.
///
/// A lift should come to [`place`](Self::place), which is a floor and not where its own middle
/// has to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wanted {
    /// Who waits.
    pub who: Entity,
    /// Where a lift should go now: to whoever waits, or to where they get off. For a door it is
    /// the other side.
    pub place: Position,
}

/// Which doors and lifts are [`Wanted`] in this tick, for systems. Scripts are told.
#[derive(Resource, Clone, Debug, Default)]
pub struct Calls(pub Vec<(Entity, Wanted)>);

/// One way through a passage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Link {
    pub passage: Entity,
    pub object: Entity,
    pub how: How,
    pub is_back: bool,
    /// Tells apart those that nobody has marked.
    pub spot: [i64; 3],
    /// How much higher than it has to a jump goes, in metres.
    pub hop: f32,
    pub from: Position,
    pub to: Position,
    /// In metres, never less than it is long, as the search counts on that.
    pub cost: f32,
}

impl Link {
    /// Whether both are the same way, seen from two tiles.
    pub fn is_same(&self, other: &Self) -> bool {
        let key = |link: &Self| (link.passage, link.is_back, link.spot);
        key(self) == key(other)
    }

    pub fn suits(&self, size: Size) -> bool {
        size.skills & self.how.bit() != 0
    }
}

/// An area at its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zone {
    middle: Position,
    turn: Quat,
    half: Vec3,
    /// Endless if it is closed.
    pub cost: f32,
}

impl Zone {
    /// The half size of the box around it.
    fn around(&self) -> Vec3 {
        let along = |axis: Vec3, half: f32| (self.turn * axis).abs() * half;
        along(Vec3::X, self.half.x) + along(Vec3::Y, self.half.y) + along(Vec3::Z, self.half.z)
    }

    pub fn meets(&self, tile: TileId) -> bool {
        let (way, around) = (self.middle - tile.corner(), self.around());
        let (side, more) = (tile.size.tile(), tile.size.cell() + tile.size.leaps());
        let is_in = |v: f32, half: f32| v + half > -more && v - half < side + more;
        is_in(way.x, around.x) && is_in(way.z, around.z)
    }

    pub fn holds(&self, feet: Position) -> bool {
        // Feet that stand on its lowest side are in it.
        let way = self.turn.inverse() * (feet + Vec3::Y * 0.1 - self.middle);
        way.abs().cmple(self.half).all()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Mark {
    /// There and back, as far as one can.
    Links([Option<Link>; 2]),
    Zone(Zone),
}

impl Mark {
    fn link(entity: Entity, passage: &Passage, at: (&Sector, &Transform)) -> Option<Self> {
        let (sector, transform) = at;
        let from = Position::new(*sector, transform.translation);
        let to = from + transform.rotation * passage.to;
        if !passage.is_open || !passage.to.is_finite() || !from.local.is_finite() {
            return None;
        }
        let far = passage.to.length();
        let extra = match passage.how {
            How::Jump | How::Drop => 0.5,
            How::Climb => far,
            How::Door => 1.5,
            How::Lift => 8.0,
        };
        let there = Link {
            passage: entity,
            object: passage.object.unwrap_or(entity),
            how: passage.how,
            is_back: false,
            spot: [0; 3],
            hop: HOP,
            from,
            to,
            cost: far + extra + passage.cost.max(0.0),
        };
        let back = Link {
            is_back: true,
            from: to,
            to: from,
            ..there
        };
        let is_both = passage.is_both && passage.how != How::Drop;
        Some(Self::Links([Some(there), is_both.then_some(back)]))
    }

    fn zone(area: &Area, (sector, transform): (&Sector, &Transform)) -> Option<Self> {
        let half = (area.size * transform.scale).abs() * 0.5;
        if !half.is_finite() || !transform.translation.is_finite() {
            return None;
        }
        Some(Self::Zone(Zone {
            middle: Position::new(*sector, transform.translation),
            turn: transform.rotation,
            half,
            cost: if area.is_closed {
                f32::INFINITY
            } else {
                area.cost.clamp(1.0, 1000.0)
            },
        }))
    }

    /// The boxes in which it changes the ground.
    fn boxes(&self) -> Vec<[Position; 2]> {
        match self {
            Self::Links(both) => {
                let links = both.iter().flatten().take(1);
                links
                    .flat_map(|l| [[l.from, l.from], [l.to, l.to]])
                    .collect()
            }
            Self::Zone(zone) => {
                let around = zone.around();
                vec![[zone.middle + -around, zone.middle + around]]
            }
        }
    }
}

/// In a fixed order, as the ways out of a tile are numbered by it.
pub(crate) type Marks = BTreeMap<(Entity, bool), Mark>;

impl Paths {
    pub(crate) fn links(&self) -> impl Iterator<Item = &Link> {
        self.marks
            .values()
            .flat_map(|mark| match mark {
                Mark::Links(both) => both.as_slice(),
                Mark::Zone(_) => &[],
            })
            .flatten()
    }

    pub(crate) fn zones(&self) -> impl Iterator<Item = &Zone> {
        self.marks.values().filter_map(|mark| match mark {
            Mark::Zone(zone) => Some(zone),
            Mark::Links(_) => None,
        })
    }
}

type Placed = (&'static Sector, &'static Transform);
type New = Or<(
    Changed<Passage>,
    Changed<Area>,
    Changed<Sector>,
    Changed<Transform>,
)>;
type Marked = Or<(With<Passage>, With<Area>)>;

/// Notices marks that come, go and change.
pub(crate) fn mark(
    mut paths: ResMut<Paths>,
    changed: Query<(), (Marked, New)>,
    passages: Query<(Entity, &Passage, Placed)>,
    areas: Query<(Entity, &Area, Placed)>,
    mut gone: (RemovedComponents<Passage>, RemovedComponents<Area>),
    mut waits: Local<Option<u64>>,
    mut last: Local<Option<u64>>,
) {
    let is_new = !changed.is_empty() || gone.0.read().count() + gone.1.read().count() > 0;
    let tick = paths.tick;
    if is_new && waits.is_none() {
        *waits = Some(last.map_or(tick, |last| tick.max(last + REST)));
    }
    if waits.is_none_or(|at| at > tick) {
        return;
    }
    (*waits, *last) = (None, Some(tick));
    let mut new = Marks::new();
    for (entity, passage, at) in &passages {
        let mark = Mark::link(entity, passage, at);
        new.extend(mark.map(|mark| ((entity, false), mark)));
    }
    for (entity, area, at) in &areas {
        let mark = Mark::zone(area, at);
        new.extend(mark.map(|mark| ((entity, true), mark)));
    }
    let old = std::mem::take(&mut paths.marks);
    let mut boxes = Vec::new();
    for (key, mark) in &old {
        if new.get(key) != Some(mark) {
            boxes.extend(mark.boxes());
        }
    }
    for (key, mark) in &new {
        if old.get(key) != Some(mark) {
            boxes.extend(mark.boxes());
        }
    }
    paths.marks = new;
    for area in boxes {
        forget(&mut paths, area);
    }
}

type Learned = (Changed<Traveller>, With<Trip>, With<Character>);

/// Everybody whose skills changed finds a new way.
pub(crate) fn relearn(mut walkers: Query<&mut crate::Way, Learned>) {
    for mut way in &mut walkers {
        way.bypass_change_detection().walk.look_again();
    }
}
