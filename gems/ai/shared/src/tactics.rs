//! Where to stand in a fight: behind cover, with a clear shot, around somebody, or in formation.

use ae_gem_navigation::{Destination, Going, Habits, HabitsOne, Nearby, Trip, Way};
use ae_gem_physics::{Character, Footing, Look, Physics, Walk};
use astra_engine::prelude::*;

use crate::danger::Dangers;
use crate::plans::Does;
use crate::sense::{Memory, Senses};
use crate::squad::{Attack, Formation, ROOM, Rank, Ring, Squad, Squads};

/// How far it looks for a place, in metres.
const REACH: f32 = 14.0;
/// How far it looks first.
const CLOSE: f32 = 6.0;
/// How many places it tests with rays.
const TESTS: usize = 96;
/// How often it tests whether its place is still good, in seconds.
const RETHINK: f32 = 0.6;
/// From its middle to a shoulder, with a little more, in metres.
const SHOULDER: f32 = 0.45;
/// How high the eyes of an enemy are above their middle, in metres.
const EYES: f32 = 0.7;
/// From this near to low cover, in metres, it crouches.
const DUCK: f32 = 1.5;
/// How many places somebody looks at who searches.
const LOOKS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Cover,
    Shot,
    /// Hidden when it crouches, and with a clear shot when it stands.
    Over,
    /// Out of reach of a danger, or behind something.
    Safe,
}

/// The place that somebody has chosen in a fight.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Post {
    why: Why,
    who: Entity,
    place: Option<Position>,
    /// Seconds until it thinks about it again.
    rest: f32,
    /// It still waits for the ground to be measured.
    is_unknown: bool,
    /// It is only hidden there if it crouches.
    is_low: bool,
    /// A script wants this in this tick, and wants to crouch.
    ducks: bool,
}

impl Post {
    pub fn place(&self) -> Option<Position> {
        self.place
    }
}

/// Where somebody has looked for somebody else.
#[derive(Component, Clone, Copy, Debug)]
pub(crate) struct Search {
    middle: Position,
    seen: [Option<Position>; LOOKS],
    count: usize,
    goal: Option<Position>,
    rest: f32,
}

/// What is the same for a single script and for one of a crowd.
trait Fights {
    fn see(&self) -> &World;
    fn who(&self) -> Entity;
    fn at(&self) -> Position;
    fn passed(&self) -> f32;
    fn chance(&mut self) -> f32;
    fn around(&self, reach: f32) -> Option<Vec<Nearby>>;
    fn go(&mut self, trip: Trip);
    fn keep<C: Component<Mutability = astra_engine::ecs::component::Mutable>>(&mut self, value: C);
}

macro_rules! fights {
    ($who:ident, $habits:ident, $put:ident) => {
        impl Fights for $who<'_> {
            fn see(&self) -> &World {
                self.peek()
            }

            fn who(&self) -> Entity {
                self.entity()
            }

            fn at(&self) -> Position {
                self.place()
            }

            fn passed(&self) -> f32 {
                self.delta()
            }

            fn chance(&mut self) -> f32 {
                self.random()
            }

            fn around(&self, reach: f32) -> Option<Vec<Nearby>> {
                $habits::nearby(self, reach)
            }

            fn go(&mut self, trip: Trip) {
                if self.get::<Trip>() != Some(&trip) {
                    self.$put(trip);
                }
            }

            fn keep<C: Component<Mutability = astra_engine::ecs::component::Mutable>>(
                &mut self,
                value: C,
            ) {
                self.$put(value);
            }
        }
    };
}

fights!(Me, Habits, insert);
fights!(One, HabitsOne, put);

fn own<C: Component + Copy>(me: &impl Fights) -> Option<C> {
    me.see().get::<C>(me.who()).copied()
}

fn real_place(world: &World, who: Entity) -> Option<Position> {
    let local = world.get::<Transform>(who)?.translation;
    Some(Position::new(*world.get::<Sector>(who)?, local))
}

/// Where somebody is, as far as it knows. Without a memory, it knows everything.
fn place_of(me: &impl Fights, who: Entity) -> Option<Position> {
    let known = me.see().get::<Memory>(me.who()).and_then(|m| m.of(who));
    known.map_or_else(|| real_place(me.see(), who), |known| Some(known.place))
}

/// How a trip to a place goes. Nothing if it is on another one.
fn way_to(me: &impl Fights, place: Position) -> Option<Going> {
    let world = me.see();
    let trip = world.get::<Trip>(me.who())?;
    if trip.to != Destination::Place(place) {
        return None;
    }
    let way = world.get::<Way>(me.who()).filter(|way| way.is_for(trip));
    Some(way.map_or(Going::Looking, Way::going))
}

/// How high its middle and its eyes are above the ground.
pub(crate) fn heights(world: &World, who: Entity) -> (f32, f32) {
    let physics = world.get_resource::<Physics>();
    let low = physics.and_then(|p| p.bounds(who));
    let own = low.zip(real_place(world, who));
    let middle = own.map_or(0.9, |([low, _], own)| (own - low).y);
    let eyes = world.get::<Senses>(who).map_or(0.7, |s| s.eyes);
    (middle, middle + eyes)
}

/// How high its head is while it crouches. Nothing for whoever cannot.
fn crouched(me: &impl Fights) -> Option<f32> {
    let world = me.see();
    let part = world.get::<Character>(me.who())?.crouch;
    let [low, high] = world.get_resource::<Physics>()?.bounds(me.who())?;
    let less = world.get::<Footing>(me.who()).map_or(0.0, Footing::low);
    (part < 1.0).then(|| ((high - low).y + less) * part)
}

/// Whether nothing still is between two places.
pub(crate) fn is_clear(physics: &Physics, from: Position, to: Position) -> bool {
    let look = Look {
        only_still: true,
        ..Look::default()
    };
    let way = to - from;
    physics.ray(from, way, way.length(), &look).is_none()
}

/// Whether a place on the ground is good, seen from an enemy.
fn is_good(me: &impl Fights, why: Why, place: Position, enemy: Position) -> bool {
    let Some(physics) = me.see().get_resource::<Physics>() else {
        return false;
    };
    let (middle, eyes) = heights(me.see(), me.who());
    let up = |y: f32| place + Vec3::Y * y;
    // From shoulder to shoulder, as nobody stands exactly at a place.
    let side = (place - enemy).cross(Vec3::Y).normalize_or_zero() * SHOULDER;
    let [left, right] = [up(eyes) + -side, up(eyes) + side];
    let is_open = |at: Position, enemy: Position| is_clear(physics, enemy, at);
    if !matches!(why, Why::Safe)
        && let Some(dangers) = me.see().get_resource::<Dangers>()
        && dangers.reaches(place, None)
    {
        return false;
    }
    let from = enemy + Vec3::Y * EYES;
    let is_hidden = |head: f32| {
        let up = Vec3::Y * (head - eyes);
        !is_open(left + up, from)
            && !is_open(right + up, from)
            && !is_open(place + Vec3::Y * middle.min(head * 0.6), from)
    };
    match why {
        // Whoever is not hidden when they crouch is not hidden when they stand.
        Why::Cover => is_hidden(crouched(me).unwrap_or(eyes)),
        Why::Shot => is_open(left, enemy) && is_open(right, enemy),
        Why::Over => {
            crouched(me).is_some_and(is_hidden) && is_open(left, enemy) && is_open(right, enemy)
        }
        // From all of them, or it would run from one into the next.
        Why::Safe => {
            let dangers = me.see().get_resource::<Dangers>();
            dangers.is_none_or(|all| {
                all.0.iter().all(|t| {
                    let is_far = (t.place - place).length() > t.reach + 0.5;
                    is_far || !is_open(up(middle), t.place + Vec3::Y * 0.2)
                })
            })
        }
    }
}

/// Whether it has to crouch at a place to be hidden from an enemy.
fn is_low(me: &impl Fights, place: Position, enemy: Position) -> bool {
    let Some(physics) = me.see().get_resource::<Physics>() else {
        return false;
    };
    let (_, eyes) = heights(me.see(), me.who());
    let side = (place - enemy).cross(Vec3::Y).normalize_or_zero() * SHOULDER;
    let head = place + Vec3::Y * eyes;
    let from = enemy + Vec3::Y * EYES;
    [side, -side]
        .iter()
        .any(|side| is_clear(physics, from, head + *side))
}

/// Where the others of its squad are or go.
pub(crate) fn taken(world: &World, who: Entity) -> Vec<Position> {
    let squad = world.get::<Squad>(who).zip(real_place(world, who));
    let (Some((squad, own)), Some(squads)) = (squad, world.get_resource::<Squads>()) else {
        return vec![];
    };
    let others = squads.members(squad).iter().filter(|m| m.0 != who);
    let near = others.filter(|(_, at)| (*at - own).length() < REACH * 2.0);
    near.map(|(who, at)| match world.get::<Trip>(*who).map(|t| t.to) {
        Some(Destination::Place(place)) => place,
        _ => *at,
    })
    .collect()
}

/// The best place around for something, first near by and then further away. An empty answer means that there is none, and nothing
/// that the ground is not known yet.
fn find(me: &impl Fights, why: Why, enemy: Position, range: [f32; 2]) -> Option<Option<Position>> {
    let taken = taken(me.see(), me.who());
    // To look twice as far takes four times as long, and is seldom needed.
    for reach in [CLOSE, REACH] {
        let found = find_within(me, why, enemy, range, reach, &taken)?;
        if found.is_some() {
            return Some(found);
        }
    }
    Some(None)
}

fn find_within(
    me: &impl Fights,
    why: Why,
    enemy: Position,
    [near, far]: [f32; 2],
    reach: f32,
    taken: &[Position],
) -> Option<Option<Position>> {
    let all = me.around(reach)?;
    // A bit for each metre in a box of 32 × 32 × 8 m.
    let mut had = [0_u64; 128];
    let mut good: Vec<(f32, Position)> = Vec::with_capacity(all.len() / 3);
    let own = me.at();
    for Nearby { place, walk } in all {
        // One for each metre is enough.
        let metre = (place - own).floor().as_ivec3();
        let bit = (metre.x & 31) | (metre.z & 31) << 5 | (metre.y & 7) << 10;
        let (slot, bit) = (&mut had[bit as usize / 64], 1 << (bit % 64));
        if *slot & bit != 0 {
            continue;
        }
        *slot |= bit;
        let there = (place - enemy).length();
        let is_taken = taken
            .iter()
            .any(|t| (*t - place).with_y(0.0).length() < ROOM);
        if is_taken || there < near || there > far {
            continue;
        }
        // Not past the enemy, and rather not next to them.
        let points = walk + (6.0 - there).max(0.0) * 4.0;
        good.push((points, place));
    }
    good.sort_by(|a, b| a.0.total_cmp(&b.0));
    // Neighbours are mostly as good or as bad as each other. So it leaves some out, and looks at
    // those again that come just before the first good one.
    let step = good.len().div_ceil(TESTS).max(1);
    let test = |i: &usize| is_good(me, why, good[*i].1, enemy);
    let Some(first) = (0..good.len()).step_by(step).find(test) else {
        return Some(None);
    };
    let best = (first.saturating_sub(step - 1)..first).find(test);
    Some(Some(good[best.unwrap_or(first)].1))
}

/// Goes to a good place and stays there as long as it is good.
fn take(me: &mut impl Fights, why: Why, who: Entity, range: [f32; 2], speed: f32) -> Does {
    let Some(enemy) = place_of(me, who) else {
        return Does::Failed;
    };
    let mut post = own::<Post>(me)
        .filter(|post| post.why == why && post.who == who)
        .unwrap_or(Post {
            why,
            who,
            place: None,
            rest: 0.0,
            is_unknown: true,
            is_low: false,
            ducks: false,
        });
    post.rest -= me.passed();
    let going = post.place.map(|place| way_to(me, place));
    if post.rest <= 0.0 {
        post.rest = RETHINK * (0.7 + 0.6 * me.chance());
        let is_still_good = post.place.is_some_and(|place| {
            let there = (place - enemy).length();
            // A little more than when it was chosen, or it would go back and forth.
            let is_near = there >= range[0] * 0.8 && there <= range[1] * 1.1;
            is_near && going != Some(Some(Going::NoWay)) && is_good(me, why, place, enemy)
        });
        if !is_still_good {
            match find(me, why, enemy, range) {
                Some(place) => {
                    (post.place, post.is_unknown) = (place, false);
                    if place.is_none() {
                        // That does not change so soon.
                        post.rest *= 2.0;
                    }
                }
                None => (post.rest, post.is_unknown) = (0.1, true),
            }
        }
        post.is_low = matches!(why, Why::Cover | Why::Over)
            && post.place.is_some_and(|place| is_low(me, place, enemy));
    }
    let does = match post.place {
        Some(place) => {
            me.go(Trip::to(place, speed));
            let far = (place - me.at()).with_y(0.0).length();
            post.ducks = post.is_low && far < DUCK;
            if way_to(me, place) == Some(Going::There) {
                Does::Done
            } else {
                Does::Busy
            }
        }
        None if post.is_unknown => Does::Busy,
        None => Does::Failed,
    };
    me.keep(post);
    does
}

/// Goes behind low cover from which it can shoot, and rises when it may.
fn fight(me: &mut impl Fights, who: Entity, range: [f32; 2], speed: f32, rises: bool) -> Does {
    let does = take(me, Why::Over, who, range, speed);
    if rises
        && does == Does::Done
        && let Some(post) = own::<Post>(me)
    {
        me.keep(Post {
            ducks: false,
            ..post
        });
    }
    does
}

/// Gets away from the danger that it has noticed. Tells from what it runs if there is no place.
fn dodge(me: &mut impl Fights, speed: f32) -> Result<Does, (Entity, f32)> {
    let world = me.see();
    let fear = world.get::<Memory>(me.who()).and_then(|m| m.fear);
    let dangers = world.get_resource::<Dangers>();
    let Some(threat) = fear.and_then(|who| dangers?.of(who).copied()) else {
        return Ok(Does::Done);
    };
    match take(me, Why::Safe, threat.who, [0.0, f32::MAX], speed) {
        Does::Failed => Err((threat.who, threat.reach)),
        does => Ok(does),
    }
}

/// Lets those crouch whose cover is low.
pub(crate) fn duck(mut all: Query<(&mut Post, &mut Walk)>) {
    all.par_iter_mut().for_each(|(mut post, mut walk)| {
        if std::mem::take(&mut post.bypass_change_detection().ducks) {
            walk.bypass_change_detection().crouch();
        }
    });
}

fn may_attack(me: &mut impl Fights, who: Entity, most: u32) -> bool {
    if me.see().get::<Squad>(me.who()).is_none() {
        return true;
    }
    let most = most.min(u32::from(u16::MAX)) as u16;
    let known = own::<Attack>(me).filter(|attack| attack.who == who);
    let attack = known.unwrap_or(Attack {
        who,
        most,
        asked: 0.0,
        may: false,
        since: 0.0,
    });
    me.keep(Attack {
        most,
        asked: 0.0,
        ..attack
    });
    attack.may
}

/// Goes to a place that moves with somebody.
fn go_along(me: &mut impl Fights, place: Position, speed: f32) -> Does {
    let trip = own::<Trip>(me);
    let old = trip.and_then(|trip| match trip.to {
        Destination::Place(old) => Some(old),
        Destination::Entity(_) => None,
    });
    // Not for every centimetre.
    let kept = old.filter(|old| (*old - place).length() < 0.4);
    let place = kept.unwrap_or(place);
    me.go(Trip::to(place, speed));
    match way_to(me, place) {
        Some(Going::There) => Does::Done,
        Some(Going::NoWay) => Does::Failed,
        _ => Does::Busy,
    }
}

fn surround(me: &mut impl Fights, who: Entity, radius: f32, speed: f32) -> Does {
    let Some(place) = place_of(me, who) else {
        return Does::Failed;
    };
    let known = own::<Ring>(me).filter(|ring| ring.who == who);
    let ring = known.unwrap_or(Ring {
        who,
        asked: 0.0,
        angle: None,
    });
    me.keep(Ring { asked: 0.0, ..ring });
    let way = (me.at() - place).with_y(0.0);
    let is_alone = me.see().get::<Squad>(me.who()).is_none();
    let angle = match ring.angle {
        Some(angle) if !is_alone => angle,
        _ if is_alone => way.x.atan2(way.z),
        _ => return Does::Busy,
    };
    let (sin, cos) = angle.sin_cos();
    let goal = Vec3::new(sin, 0.0, cos);
    // Whoever is on the other side goes around, and not through the middle.
    let now = way.normalize_or(goal);
    let goal = if now.dot(goal) < 0.4 && way.length() < radius * 2.0 {
        let side = if now.cross(goal).y < 0.0 { -1.0 } else { 1.0 };
        Quat::from_rotation_y(side) * now
    } else {
        goal
    };
    // Its feet are below its middle, and so are those of the other one.
    let (middle, _) = heights(me.see(), me.who());
    let does = go_along(me, place + goal * radius + Vec3::Y * -middle, speed);
    if does == Does::Failed {
        // A wall is there. It is still better to be near.
        me.go(Trip {
            near: radius,
            ..Trip::after(who, speed)
        });
        return Does::Busy;
    }
    does
}

fn follow(me: &mut impl Fights, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does {
    let world = me.see();
    let (Some(place), Some(turn)) = (
        real_place(world, who),
        world.get::<Transform>(who).map(|t| t.rotation),
    ) else {
        return Does::Failed;
    };
    let known = own::<Rank>(me).filter(|rank| rank.who == who);
    let rank = known.unwrap_or(Rank {
        who,
        asked: 0.0,
        seat: None,
        of: 1,
    });
    me.keep(Rank { asked: 0.0, ..rank });
    let Some(seat) = rank.seat else {
        return Does::Busy;
    };
    // Only around the vertical, and along its way if it walks.
    let walks = me.see().get::<ae_gem_physics::Footing>(who);
    let walks = walks.map_or(Vec3::ZERO, ae_gem_physics::Footing::speed);
    let ahead = if walks.with_y(0.0).length() > 0.5 {
        walks
    } else {
        turn * Vec3::NEG_Z
    };
    let ahead = ahead.with_y(0.0).normalize_or(Vec3::NEG_Z);
    let right = ahead.cross(Vec3::Y);
    let seat = formation.place(seat, rank.of, gap);
    let (middle, _) = heights(me.see(), me.who());
    let goal = place + (right * seat.x - ahead * seat.z - Vec3::Y * middle);
    // Whoever stays behind runs a little.
    let behind = (goal - me.at()).with_y(0.0).length();
    let speed = speed * (0.9 + behind * 0.15).clamp(1.0, 1.4);
    let does = go_along(me, goal + walks * 0.3, speed);
    if does == Does::Failed {
        // In a narrow street, one after the other.
        me.go(Trip {
            near: gap,
            ..Trip::after(who, speed)
        });
        return Does::Busy;
    }
    does
}

fn search(me: &mut impl Fights, middle: Position, radius: f32, speed: f32) -> Does {
    let known = own::<Search>(me).filter(|s| (s.middle - middle).length() < 3.0);
    let mut search = known.unwrap_or(Search {
        middle,
        seen: [None; LOOKS],
        count: 0,
        goal: None,
        rest: 0.4,
    });
    if let Some(goal) = search.goal {
        match way_to(me, goal) {
            Some(Going::There) => {
                search.rest -= me.passed();
                if search.rest > 0.0 {
                    me.keep(search);
                    return Does::Busy;
                }
            }
            Some(Going::NoWay) => {}
            _ => {
                me.go(Trip::to(goal, speed));
                return Does::Busy;
            }
        }
        search.goal = None;
    }
    if search.count >= LOOKS {
        me.keep(search);
        return Does::Done;
    }
    let goal = if search.count == 0 {
        // First where they were seen last.
        Some(middle)
    } else {
        let Some(all) = me.around(REACH) else {
            return Does::Busy;
        };
        let taken = taken(me.see(), me.who());
        let is_new = |place: Position| {
            let seen = search.seen.iter().flatten();
            let far = |other: &Position| (*other - place).with_y(0.0).length() > 3.0;
            (place - middle).with_y(0.0).length() < radius && seen.chain(&taken).all(far)
        };
        let mut good: Vec<Nearby> = all.into_iter().filter(|n| n.walk > 2.0).collect();
        good.retain(|n| is_new(n.place));
        // What it can see from here needs no visit, so it looks behind things first.
        let eyes = heights(me.see(), me.who()).1;
        let physics = me.see().get_resource::<Physics>();
        let from = me.at() + Vec3::Y * 0.7;
        let step = (good.len() / TESTS).max(1);
        let is_hidden =
            |n: &&Nearby| physics.is_some_and(|p| !is_clear(p, from, n.place + Vec3::Y * eyes));
        let hidden = good.iter().step_by(step).find(is_hidden).map(|n| n.place);
        let any = (me.chance() * good.len() as f32) as usize;
        hidden.or_else(|| good.get(any).map(|n| n.place))
    };
    let Some(goal) = goal else {
        search.count = LOOKS;
        me.keep(search);
        return Does::Done;
    };
    search.seen[search.count] = Some(goal);
    search.count += 1;
    search.goal = Some(goal);
    search.rest = 0.4 + me.chance() * 0.8;
    me.go(Trip::to(goal, speed));
    me.keep(search);
    Does::Busy
}

/// Working together and choosing good places, for [`Me`]. Say these in every tick as long as they
/// should go on. Most of them answer with [`Does`], so that they fit into a
/// [plan](crate::plan).
///
/// ```
/// use ae_gem_ai::{Aware, Does, Tactics};
/// use astra_engine::prelude::*;
///
/// script! {
///     /// Shoots when it is its turn, and hides as long as others do.
///     struct Soldier {
///         reload: f32,
///     }
/// }
///
/// impl Script for Soldier {
///     fn fixed_update(&mut self, me: &mut Me) {
///         let Some(foe) = me.foe() else { return };
///         self.reload -= me.delta();
///         if !me.may_attack(foe.who, 2) {
///             me.take_cover(foe.who, 4.5);
///         } else if me.take_shot(foe.who, 4.0, 15.0, 4.0) == Does::Done && self.reload <= 0.0 {
///             self.reload = 0.5;
///             log::info!("{} shoots", me.name());
///         }
///     }
/// }
/// ```
pub trait Tactics {
    /// The others of its [`Squad`].
    fn mates(&self) -> Vec<Entity>;
    /// Whether it is its turn to attack somebody, so that not all of a squad do so at once. At
    /// most so many may. After 3 s others get their turn. Without a squad it always may.
    fn may_attack(&mut self, who: Entity, most: u32) -> bool;
    /// Goes behind something that hides it from somebody, and crouches there if it is low. Done as
    /// long as it is there, and failed if there is nothing within 14 m.
    fn take_cover(&mut self, from: Entity, speed: f32) -> Does;
    /// Goes behind something low, between two distances from somebody, where it is hidden as long
    /// as it crouches, and can shoot when it stands. It crouches there, and stands up as long as
    /// `rises` is true. Done as long as it is there, and failed if there is no such place.
    fn fight_from_cover(
        &mut self,
        who: Entity,
        near: f32,
        far: f32,
        speed: f32,
        rises: bool,
    ) -> Does;
    /// Runs away from the [`danger`](crate::Aware::danger) that it has noticed: behind something,
    /// or as far as it takes. Done as soon as it is safe.
    fn dodge(&mut self, speed: f32) -> Does;
    /// Goes to the nearest place between two distances from which nothing is between it and
    /// somebody. Done as long as it is there.
    fn take_shot(&mut self, at: Entity, near: f32, far: f32, speed: f32) -> Does;
    /// Goes around somebody together with all of its squad who do the same, with the same room
    /// between them. Done as long as it is at its place.
    fn surround(&mut self, who: Entity, radius: f32, speed: f32) -> Does;
    /// Walks with somebody in a formation, with some metres between two. Everybody who follows
    /// the same one gets a place of their own. Done as long as it is there.
    fn follow(&mut self, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does;
    /// Looks for somebody around a place: there first, and then behind the things around it, each
    /// of a squad somewhere else. Done once it has looked at six places.
    fn search(&mut self, place: Position, radius: f32, speed: f32) -> Does;
}

/// The same as [`Tactics`], for [`One`] of a crowd.
pub trait TacticsOne {
    /// The others of its [`Squad`].
    fn mates(&self) -> Vec<Entity>;
    /// Whether it is its turn, as [`Tactics::may_attack`].
    fn may_attack(&mut self, who: Entity, most: u32) -> bool;
    /// Goes behind something, as [`Tactics::take_cover`].
    fn take_cover(&mut self, from: Entity, speed: f32) -> Does;
    /// Shoots over low cover, as [`Tactics::fight_from_cover`].
    fn fight_from_cover(
        &mut self,
        who: Entity,
        near: f32,
        far: f32,
        speed: f32,
        rises: bool,
    ) -> Does;
    /// Runs away from danger, as [`Tactics::dodge`].
    fn dodge(&mut self, speed: f32) -> Does;
    /// Goes where it can shoot from, as [`Tactics::take_shot`].
    fn take_shot(&mut self, at: Entity, near: f32, far: f32, speed: f32) -> Does;
    /// Goes around somebody, as [`Tactics::surround`].
    fn surround(&mut self, who: Entity, radius: f32, speed: f32) -> Does;
    /// Walks in a formation, as [`Tactics::follow`].
    fn follow(&mut self, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does;
    /// Looks for somebody, as [`Tactics::search`].
    fn search(&mut self, place: Position, radius: f32, speed: f32) -> Does;
}

macro_rules! tactics {
    ($name:ident, $who:ident, $habits:ident) => {
        impl $name for $who<'_> {
            fn mates(&self) -> Vec<Entity> {
                let world = self.peek();
                let squad = world.get::<Squad>(self.entity());
                let all = squad.zip(world.get_resource::<Squads>());
                let all = all.map_or(&[][..], |(squad, squads)| squads.members(squad));
                let others = all.iter().map(|m| m.0).filter(|m| *m != self.entity());
                others.collect()
            }

            fn may_attack(&mut self, who: Entity, most: u32) -> bool {
                may_attack(self, who, most)
            }

            fn take_cover(&mut self, from: Entity, speed: f32) -> Does {
                take(self, Why::Cover, from, [2.0, f32::MAX], speed)
            }

            fn fight_from_cover(
                &mut self,
                who: Entity,
                near: f32,
                far: f32,
                speed: f32,
                rises: bool,
            ) -> Does {
                fight(self, who, [near, far], speed, rises)
            }

            fn dodge(&mut self, speed: f32) -> Does {
                dodge(self, speed).unwrap_or_else(|(who, far)| {
                    // Nothing near is safe, so it only runs.
                    $habits::flee(self, who, far + 1.0, speed);
                    Does::Busy
                })
            }

            fn take_shot(&mut self, at: Entity, near: f32, far: f32, speed: f32) -> Does {
                take(self, Why::Shot, at, [near, far], speed)
            }

            fn surround(&mut self, who: Entity, radius: f32, speed: f32) -> Does {
                surround(self, who, radius, speed)
            }

            fn follow(&mut self, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does {
                follow(self, who, formation, gap, speed)
            }

            fn search(&mut self, place: Position, radius: f32, speed: f32) -> Does {
                search(self, place, radius, speed)
            }
        }
    };
}

tactics!(Tactics, Me, Habits);
tactics!(TacticsOne, One, HabitsOne);
