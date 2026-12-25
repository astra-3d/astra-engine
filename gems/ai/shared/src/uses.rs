//! Things that somebody can use, such as a bench, a well or a machine gun, and who has which
//! place at them.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use astra_engine::ecs::entity::EntityHashMap;
use astra_engine::prelude::*;

/// What somebody wants to use ends if they do not say so again for this long, in seconds.
const ASKED: f32 = 0.25;
/// How long somebody waits until it looks again when all places are taken, in seconds.
const AGAIN: f32 = 0.5;
/// How many look for a place in a tick. More have to wait for the next one.
const LOOKS: usize = 128;
/// The side of a square in which things are looked up, in metres.
const SQUARE: f32 = 16.0;

/// Something that others can use, each at a place of their own.
///
/// ```
/// use ae_gem_ai::Usable;
/// use astra_engine::prelude::*;
///
/// // A bench for two. They sit beside each other and look ahead.
/// let bench = Usable::new(["sit"]).with_spot(Vec3::X * -0.4, 0.0).with_spot(Vec3::X * 0.4, 0.0);
/// assert_eq!(bench.spots().len(), 2);
/// ```
#[derive(Component, Clone, Debug, Default, PartialEq)]
#[require(Transform)]
pub struct Usable {
    words: Vec<Arc<str>>,
    spots: Vec<(Vec3, f32)>,
    /// How long nobody can have a place again after somebody has left it, in seconds.
    pub rests: f32,
    /// The movement that the model of somebody does who uses it, or nothing. Behaviours begin it
    /// if they are built with the feature `animation`.
    pub movement: Arc<str>,
}

impl Usable {
    /// Something for one or more purposes. As long as it has no spots, one can use it from where
    /// it is.
    pub fn new<'a>(words: impl IntoIterator<Item = &'a str>) -> Self {
        let words = words.into_iter().map(str::trim).filter(|w| !w.is_empty());
        Self {
            words: words.map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Adds a place for one, seen from the object, in metres. `turn` is where somebody looks who
    /// is there, in degrees to the left from where the object looks.
    #[must_use]
    pub fn with_spot(mut self, at: Vec3, turn: f32) -> Self {
        self.spots.push((at, turn));
        self
    }

    /// What it is for.
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.words.iter().map(|w| &**w)
    }

    /// The places at it, with where somebody looks there.
    pub fn spots(&self) -> &[(Vec3, f32)] {
        const HERE: &[(Vec3, f32)] = &[(Vec3::ZERO, 0.0)];
        if self.spots.is_empty() {
            HERE
        } else {
            &self.spots
        }
    }
}

/// A place at something that somebody has for itself.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// What it belongs to.
    pub thing: Entity,
    /// Which one of its places it is.
    pub number: u16,
    /// Where it is.
    pub place: Position,
    /// How somebody stands there.
    pub turn: Quat,
}

/// Said to the scripts of a thing when somebody begins to use it, and when they end.
#[derive(Clone, Debug, PartialEq)]
pub struct Used {
    /// Who uses it.
    pub who: Entity,
    /// What for.
    pub what: Arc<str>,
    /// At which one of its places.
    pub number: u16,
    /// Whether it is over.
    pub is_over: bool,
}

/// Wants to use something.
#[derive(Component, Clone, Debug)]
pub(crate) struct Seeks {
    what: Arc<str>,
    reach: f32,
    /// Seconds since it said so.
    asked: f32,
    /// Until it looks again.
    waits: f32,
    got: Option<Spot>,
}

/// Who uses what.
#[derive(Resource, Debug, Default)]
pub(crate) struct Uses {
    /// Things for a purpose, by their square.
    things: HashMap<(Arc<str>, [i32; 2]), Vec<Entity>>,
    /// In which square each of them is.
    squares: EntityHashMap<[i32; 2]>,
    /// How many squares there are for a purpose, from the first one to the last one.
    ranges: HashMap<Arc<str>, [[i32; 2]; 2]>,
    taken: HashMap<(Entity, u16), Entity>,
    /// The place that somebody has.
    own: EntityHashMap<(Entity, u16)>,
    /// Places that rest, and for how long.
    rest: BTreeMap<(Entity, u16), f32>,
}

/// Where something is, in metres from the middle of the world. It is only for squares.
fn square(place: Position) -> [i32; 2] {
    let at = place - Position::default();
    [at.x, at.z].map(|v| (v / SQUARE).floor() as i32)
}

type Thing = (Entity, &'static Usable, &'static Sector, &'static Transform);
type Moved = Or<(Changed<Transform>, Changed<Sector>)>;
type Changes<'w, 's> = (
    Query<'w, 's, (), Changed<Usable>>,
    Query<'w, 's, (Entity, &'static Sector, &'static Transform), (With<Usable>, Moved)>,
    RemovedComponents<'w, 's, Usable>,
);

/// Gives places to those who want one.
pub(crate) fn settle(
    mut commands: Commands,
    mut uses: ResMut<Uses>,
    mut all: Query<(Entity, &mut Seeks, &Sector, &Transform)>,
    things: Query<Thing>,
    (changed, moved, mut removed): Changes,
    mut left: RemovedComponents<Seeks>,
    time: Res<TickTime>,
) {
    let uses = &mut *uses;
    let is_moved = !moved.is_empty();
    // What only moves a little stays in its square.
    let mut far = moved.iter().filter(|(entity, sector, transform)| {
        let place = Position::new(**sector, transform.translation);
        uses.squares.get(entity) != Some(&square(place))
    });
    let is_new = far.next().is_some() || !changed.is_empty() || removed.read().count() > 0;
    if is_new {
        uses.gather(&things);
    }
    let delta = time.delta.as_secs_f32();
    uses.rest.retain(|_, left| {
        *left -= delta;
        *left > 0.0
    });
    for entity in left.read() {
        uses.leave(entity, &things);
    }
    if all.is_empty() {
        return;
    }
    let mut waiting = Vec::new();
    for (entity, mut seeks, ..) in &mut all {
        let seeks = seeks.bypass_change_detection();
        seeks.asked += delta;
        seeks.waits -= delta;
        if seeks.asked > ASKED {
            commands.entity(entity).remove::<Seeks>();
            continue;
        }
        if is_new || is_moved {
            // Who has a place keeps it, wherever the thing goes.
            seeks.got = seeks.got.and_then(|spot| {
                let (_, usable, sector, transform) = things.get(spot.thing).ok()?;
                let is_for = usable.words.contains(&seeks.what);
                let own = usable.spots().get(usize::from(spot.number));
                let own = own.filter(|_| is_for)?;
                Some(spot_at(spot.thing, spot.number, *own, *sector, transform))
            });
        }
        if seeks.got.is_none() {
            // What it had before, if it wants something else now.
            uses.leave(entity, &things);
            if seeks.waits <= 0.0 {
                waiting.push((seeks.waits, entity));
            }
        }
    }
    // Whoever has waited the longest is the first, and then whoever came first into the world. So
    // it is the same each time.
    waiting.sort_unstable_by(|a, b| {
        let index = a.1.index_u32().cmp(&b.1.index_u32());
        a.0.total_cmp(&b.0).then(index)
    });
    for (_, entity) in waiting.into_iter().take(LOOKS) {
        let Ok((_, mut seeks, sector, transform)) = all.get_mut(entity) else {
            continue;
        };
        let seeks = seeks.bypass_change_detection();
        let place = Position {
            sector: *sector,
            local: transform.translation,
        };
        seeks.got = uses.nearest(&things, &seeks.what, place, seeks.reach);
        match seeks.got {
            Some(spot) => {
                uses.taken.insert((spot.thing, spot.number), entity);
                uses.own.insert(entity, (spot.thing, spot.number));
            }
            // Not all in the same tick.
            None => seeks.waits = AGAIN * (1.0 + 0.1 * (entity.index_u32() % 8) as f32),
        }
    }
}

fn spot_at(
    thing: Entity,
    number: u16,
    (at, turn): (Vec3, f32),
    sector: Sector,
    transform: &Transform,
) -> Spot {
    // Things are often stretched boxes, and metres stay metres.
    let local = transform.translation + transform.rotation * at;
    Spot {
        thing,
        number,
        place: Position { sector, local },
        turn: transform.rotation * Quat::from_rotation_y(turn.to_radians()),
    }
}

impl Uses {
    /// Gives a place back.
    fn leave(&mut self, who: Entity, things: &Query<Thing>) {
        let Some(spot) = self.own.remove(&who) else {
            return;
        };
        self.taken.remove(&spot);
        let usable = things.get(spot.0).map(|(_, usable, ..)| usable);
        if let Some(rests) = usable.map(|u| u.rests).ok().filter(|r| *r > 0.0) {
            self.rest.insert(spot, rests);
        }
    }

    fn gather(&mut self, things: &Query<Thing>) {
        self.things.clear();
        self.ranges.clear();
        self.squares.clear();
        for (entity, usable, sector, transform) in things {
            let at = square(Position {
                sector: *sector,
                local: transform.translation,
            });
            self.squares.insert(entity, at);
            for word in &usable.words {
                let key = (Arc::clone(word), at);
                self.things.entry(key).or_default().push(entity);
                let range = self.ranges.entry(Arc::clone(word)).or_insert([at, at]);
                for axis in 0..2 {
                    range[0][axis] = range[0][axis].min(at[axis]);
                    range[1][axis] = range[1][axis].max(at[axis]);
                }
            }
        }
    }

    /// The nearest place that nobody has.
    fn nearest(
        &self,
        things: &Query<Thing>,
        what: &Arc<str>,
        place: Position,
        reach: f32,
    ) -> Option<Spot> {
        let [low, high] = *self.ranges.get(what)?;
        let middle = square(place);
        let mut best: Option<(f32, Spot)> = None;
        let order = |(thing, number): (Entity, u16)| (thing.index_u32(), number);
        let look = |at: [i32; 2], best: &mut Option<(f32, Spot)>| {
            let some = self.things.get(&(Arc::clone(what), at));
            for entity in some.into_iter().flatten() {
                let Ok((_, usable, sector, transform)) = things.get(*entity) else {
                    continue;
                };
                for (number, own) in (0u16..).zip(usable.spots()) {
                    let key = (*entity, number);
                    if self.taken.contains_key(&key) || self.rest.contains_key(&key) {
                        continue;
                    }
                    let spot = spot_at(*entity, number, *own, *sector, transform);
                    let far = (spot.place - place).length();
                    // The same for two that are as near, whatever the order in the world is.
                    let is_better = best.is_none_or(|(least, old)| {
                        far < least || (far <= least && order(key) < order((old.thing, old.number)))
                    });
                    if far <= reach && is_better {
                        *best = Some((far, spot));
                    }
                }
            }
        };
        let most = (reach / SQUARE).ceil().min(10_000.0) as i32 + 1;
        for ring in 0..=most {
            // All further rings are outside of what is there.
            let is_beyond = (0..2).all(|i| middle[i] - ring < low[i] && middle[i] + ring > high[i]);
            for z in (middle[1] - ring).max(low[1])..=(middle[1] + ring).min(high[1]) {
                let is_edge = (z - middle[1]).abs() == ring;
                let step = if is_edge {
                    1
                } else {
                    (2 * ring).max(1) as usize
                };
                for x in (middle[0] - ring..=middle[0] + ring).step_by(step) {
                    look([x, z], &mut best);
                }
            }
            // What is in the next ring is at least this far away. Spots can be a little outside
            // of the square of their thing.
            let is_sure = best.is_some_and(|(far, _)| far < (ring as f32 - 0.25) * SQUARE);
            if is_beyond || is_sure {
                break;
            }
        }
        best.map(|(_, spot)| spot)
    }

    /// Who has a place at something.
    pub fn at(&self, thing: Entity) -> impl Iterator<Item = Entity> {
        let own = self.taken.iter().filter(move |((t, _), _)| *t == thing);
        let mut all: Vec<_> = own.map(|((_, number), who)| (*number, *who)).collect();
        all.sort_unstable();
        all.into_iter().map(|(_, who)| who)
    }
}

fn wish(old: Option<&Seeks>, what: &str, reach: f32) -> Seeks {
    match old.filter(|s| *s.what == *what) {
        Some(old) => Seeks {
            reach,
            asked: 0.0,
            ..old.clone()
        },
        None => Seeks {
            what: what.into(),
            reach,
            asked: 0.0,
            waits: 0.0,
            got: None,
        },
    }
}

/// Using things in the world, for [`Me`]. The part **Something to use** says what they are for.
///
/// ```
/// use ae_gem_ai::UsesThings;
/// use ae_gem_navigation::Travels;
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Sits down on the nearest bench that is free.
///     struct Tired {}
/// }
///
/// impl Script for Tired {
///     fn fixed_update(&mut self, me: &mut Me) {
///         if let Some(spot) = me.seek("sit", 40.0) {
///             me.go_to(spot.place.local, 1.4);
///             if me.has_arrived() {
///                 me.set_rotation(spot.turn);
///             }
///         }
///     }
/// }
/// ```
pub trait UsesThings {
    /// Wants a place at the nearest thing for a purpose, up to some metres away. It has to be
    /// said in every tick, and from the next one on the place belongs to it. Nothing as long as
    /// there is none.
    fn seek(&mut self, what: &str, reach: f32) -> Option<Spot>;
    /// Leaves the place for others at once.
    fn leave_spot(&mut self);
    /// Everybody who has a place at this object.
    fn users(&self) -> Vec<Entity>;
}

macro_rules! uses {
    ($who:ident, $put:ident, $take:expr) => {
        impl UsesThings for $who<'_> {
            fn seek(&mut self, what: &str, reach: f32) -> Option<Spot> {
                let old = self.get::<Seeks>();
                let same =
                    old.filter(|old| *old.what == *what && old.reach.to_bits() == reach.to_bits());
                // It is said in every tick, and needs to be heard only now and then.
                if let Some(old) = same.filter(|old| old.asked < ASKED * 0.4) {
                    return old.got;
                }
                let new = wish(old, what, reach);
                let got = new.got;
                self.$put(new);
                got
            }

            fn leave_spot(&mut self) {
                ($take)(self);
            }

            fn users(&self) -> Vec<Entity> {
                let uses = self.peek().get_resource::<Uses>();
                uses.map_or(vec![], |uses| uses.at(self.entity()).collect())
            }
        }
    };
}

fn forget(me: &mut Me<'_>) {
    let own = me.entity();
    if let Ok(mut own) = me.world().get_entity_mut(own) {
        own.remove::<Seeks>();
    }
}

uses!(Me, insert, forget);
uses!(One, put, |me: &mut One<'_>| me.later(forget));

/// Tells a thing, and the behaviour that it has, that somebody uses it.
pub(crate) fn tell_used(me: &mut Me<'_>, spot: Spot, what: &Arc<str>, is_over: bool) {
    let who = me.entity();
    let used = Used {
        who,
        what: Arc::clone(what),
        number: spot.number,
        is_over,
    };
    let event = if is_over { "left" } else { "used" };
    let world = me.world();
    if let Some(mut brain) = world.get_mut::<crate::mind::Brain>(spot.thing) {
        brain.fire_by(event, who);
    }
    astra_engine::script::tell(world, Some(spot.thing), used);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::AiGem;
    use ae_gem_navigation::NavigationGem;
    use ae_gem_physics::PhysicsGem;

    fn world() -> App {
        let mut app = App::new();
        app.add_gem(PhysicsGem)
            .add_gem(NavigationGem)
            .add_gem(AiGem)
            .set_tick_rate(TickRate::new(60).unwrap());
        app.run_ticks(0).unwrap();
        app
    }

    fn seek(app: &mut App, who: &[Entity], what: &str, reach: f32) -> Vec<Option<Spot>> {
        for _ in 0..3 {
            for one in who {
                Me::of(app.world_mut(), *one).seek(what, reach);
            }
            app.run_ticks(1).unwrap();
        }
        let ask = |one: &Entity| Me::of(app.world_mut(), *one).seek(what, reach);
        who.iter().map(ask).collect()
    }

    fn at(x: f32) -> Transform {
        Transform::at(Vec3::X * x)
    }

    #[test]
    fn everybody_has_a_place_of_their_own() {
        let mut app = world();
        let world = app.world_mut();
        let bench = Usable::new(["sit", "sleep"]);
        let bench = bench
            .with_spot(Vec3::X * -0.5, 90.0)
            .with_spot(Vec3::X * 0.5, 0.0);
        let turned = Transform {
            rotation: Quat::from_rotation_y(std::f32::consts::FRAC_PI_2),
            scale: Vec3::splat(3.0),
            ..at(100.0)
        };
        let near = world.spawn((bench.clone(), at(5.0))).id();
        let far = world.spawn((bench, turned)).id();
        let all: Vec<Entity> = (0..5)
            .map(|_| world.spawn(Transform::default()).id())
            .collect();
        let spots = seek(&mut app, &all, "sit", 200.0);
        let things: Vec<_> = spots
            .iter()
            .map(|s| s.map(|s| (s.thing, s.number)))
            .collect();
        let wanted = [
            Some((near, 0)),
            Some((near, 1)),
            Some((far, 1)),
            Some((far, 0)),
            None,
        ];
        // Both places of the turned one are nearly as near, so only their number is asked.
        assert_eq!(things[..2], wanted[..2]);
        let mut others = [things[2].unwrap(), things[3].unwrap()];
        others.sort_unstable();
        assert_eq!(others, [(far, 0), (far, 1)]);
        assert_eq!(things[4], None);
        let place = spots[2].unwrap().place - Position::default();
        assert!((place.x - 100.0).abs() < 0.01 && (place.z.abs() - 0.5).abs() < 0.01);
        assert_eq!(Me::of(app.world_mut(), near).users(), all[..2]);
        // Who is no longer interested leaves it to the next one.
        app.world_mut().entity_mut(all[0]).remove::<Seeks>();
        app.run_ticks(60).unwrap();
        let last = seek(&mut app, &all[4..], "sit", 200.0);
        assert_eq!(last[0].unwrap().thing, near);
        assert_eq!(seek(&mut app, &all[..1], "drink", 200.0), [None]);
        assert_eq!(seek(&mut app, &all[1..2], "sleep", 1.0), [None]);
    }

    #[test]
    fn a_place_rests_when_somebody_has_left_it() {
        let mut app = world();
        let mut well = Usable::new(["drink"]);
        well.rests = 1.0;
        app.world_mut().spawn((well, at(3.0)));
        let who = app.world_mut().spawn(Transform::default()).id();
        assert!(seek(&mut app, &[who], "drink", 9.0)[0].is_some());
        app.run_ticks(30).unwrap();
        assert!(seek(&mut app, &[who], "drink", 9.0)[0].is_none());
        app.run_ticks(60).unwrap();
        assert!(seek(&mut app, &[who], "drink", 9.0)[0].is_some());
    }
}
