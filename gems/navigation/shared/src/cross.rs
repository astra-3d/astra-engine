//! Takes walkers through passages: jumps, ladders, doors and lifts.

use ae_gem_physics::{Character, Footing, Look, Physics, Walk};
use astra_engine::prelude::*;
use astra_engine::script::tell;

use crate::mark::{Calls, How, Link, Wanted};
use crate::walk::{AGAIN, stop};
use crate::{Going, Paths, Trip, Way};

/// It is at a place if it is this near, in metres.
const NEAR: f32 = 0.12;
/// How far above the edge it climbs.
const OVER: f32 = 0.06;
/// How much room there is between two on a ladder, from foot to foot.
const RUNG: f32 = 2.2;
/// How long somebody waits for a door and for a lift, in seconds.
const DOOR: f32 = 20.0;
const LIFT: f32 = 60.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    /// To the exact beginning.
    Begin,
    /// Until the door is open or the lift is there.
    Wait,
    /// In the air, up or down.
    Act,
    /// On the lift, before it goes.
    Enter,
    /// On the lift.
    Ride,
    /// The rest, over level ground.
    Leave,
}

/// Somebody who is in a passage.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Cross {
    pub link: Link,
    stage: Stage,
    /// How long it is in this stage.
    time: f32,
    /// How long it has not got on.
    held: f32,
    /// How high the lift was in the last tick.
    top: f32,
}

impl Cross {
    pub fn new(link: Link) -> Self {
        Self {
            link,
            stage: Stage::Begin,
            time: 0.0,
            held: 0.0,
            top: f32::NAN,
        }
    }

    fn turn(&mut self, stage: Stage) {
        (self.stage, self.time, self.held) = (stage, 0.0, 0.0);
    }
}

type Crossing = (
    Entity,
    &'static Trip,
    &'static mut Way,
    &'static mut Walk,
    &'static Footing,
    &'static Character,
    &'static Sector,
    &'static Transform,
);

/// Somebody on a ladder.
struct Rung {
    passage: Entity,
    is_back: bool,
    /// The height of its feet.
    at: f32,
}

/// Who is on ladders, and who is the next.
#[derive(Default)]
pub(crate) struct Ladders {
    busy: Vec<Rung>,
    /// For each ladder the one who is the nearest to it, and how far that is.
    next: Vec<(Entity, Entity, f32)>,
}

impl Ladders {
    fn look(&mut self, walkers: &Query<Crossing>) {
        self.busy.clear();
        self.next.clear();
        for (entity, _, way, _, _, _, sector, transform) in walkers {
            let climbs = way.walk.cross.as_ref();
            let Some(cross) = climbs.filter(|cross| cross.link.how == How::Climb) else {
                continue;
            };
            let passage = cross.link.passage;
            let feet = Position::new(*sector, transform.translation) + Vec3::Y * -way.walk.leg;
            if cross.stage != Stage::Begin {
                self.busy.push(Rung {
                    passage,
                    is_back: cross.link.is_back,
                    at: feet.local.y,
                });
                continue;
            }
            let far = (cross.link.from - feet).length();
            match self.next.iter_mut().find(|(known, ..)| *known == passage) {
                Some(next) if next.2 <= far => {}
                Some(next) => *next = (passage, entity, far),
                None => self.next.push((passage, entity, far)),
            }
        }
    }
}

/// How it goes on after a tick.
enum Next {
    Goes,
    Done,
    /// It did not work, so it looks for a way from where it is.
    Fails,
    /// Nobody opens.
    Shut,
}

/// One walker in a tick.
struct Step<'a> {
    entity: Entity,
    physics: &'a Physics,
    walk: &'a mut Walk,
    footing: &'a Footing,
    cross: &'a mut Cross,
    calls: &'a mut Vec<(Entity, Wanted)>,
    place: Position,
    feet: Position,
    radius: f32,
    height: f32,
    speed: f32,
    gravity: f32,
    delta: f32,
}

impl Step<'_> {
    /// Goes straight to a place, past everybody else, and tells how far that is. For whoever has
    /// their turn, or those who wait would never let them through.
    fn pass(&mut self, to: Position, speed: f32) -> f32 {
        self.walk.slip();
        self.go(to, speed)
    }

    /// Goes straight to a place and tells how far that is.
    fn go(&mut self, to: Position, speed: f32) -> f32 {
        let rest = (to - self.place).with_y(0.0);
        let far = rest.length();
        let mut wish = rest.normalize_or_zero() * speed.min(far / self.delta);
        let is_held = far > NEAR && self.footing.speed().dot(wish) < 0.3 * wish.length_squared();
        self.cross.held = if is_held {
            self.cross.held + self.delta
        } else {
            (self.cross.held - self.delta).max(0.0)
        };
        if self.cross.held > 0.4 {
            // Somebody is in the way. Everybody goes round to their right.
            wish = Quat::from_rotation_y(-1.0) * wish;
        }
        self.walk.velocity = wish;
        far
    }

    fn is_down(&self) -> bool {
        self.footing.ground().is_some()
    }

    fn call(&mut self, place: Position) {
        // At once, and then once in a second.
        let now = self.cross.time;
        if now == 0.0 || now.floor() > (now - self.delta).floor() {
            let who = self.entity;
            self.calls
                .push((self.cross.link.object, Wanted { who, place }));
        }
    }

    fn jump(&mut self) -> Next {
        let link = self.cross.link;
        if self.cross.stage == Stage::Begin {
            let far = self.pass(link.from, self.speed);
            if far < NEAR && self.is_down() {
                let way = link.to - self.feet;
                let high = way.y.max(0.0) + link.hop;
                let time = (2.0 * high / self.gravity).sqrt()
                    + (2.0 * (high - way.y) / self.gravity).sqrt();
                let level = way.with_y(0.0) / time;
                let up = (2.0 * self.gravity * high).sqrt();
                self.walk.velocity = level;
                self.walk.fling(level.with_y(up));
                self.cross.turn(Stage::Act);
            }
            return Next::Goes;
        }
        if self.cross.time > 0.15 && self.is_down() {
            return Next::Done;
        }
        Next::Goes
    }

    fn fall(&mut self) -> Next {
        let link = self.cross.link;
        if self.cross.stage == Stage::Begin {
            if self.pass(link.from, self.speed) < NEAR {
                self.cross.turn(Stage::Act);
            }
            return Next::Goes;
        }
        let below = self.feet - link.to;
        if self.is_down() {
            let far = self.go(link.to, self.speed);
            return if below.y < 0.5 || far < NEAR {
                Next::Done
            } else if self.cross.time > 4.0 {
                Next::Fails
            } else {
                Next::Goes
            };
        }
        // So that it comes down where it should.
        let speed = self.footing.speed().y;
        let deep = below.y.max(0.0);
        let left = (speed + (speed * speed + 2.0 * self.gravity * deep).sqrt()) / self.gravity;
        let level = below.with_y(0.0) * -1.0 / left.max(self.delta);
        self.walk.velocity = level.clamp_length_max(self.speed);
        Next::Goes
    }

    fn climb(&mut self, ladders: &mut Ladders) -> Next {
        let link = self.cross.link;
        let rise = link.to - link.from;
        let is_up = rise.y >= 0.0;
        let speed = (self.speed * 0.6).clamp(0.6, 3.0);
        let high = self.feet - link.to;
        match self.cross.stage {
            Stage::Begin => {
                let own = |rung: &&Rung| rung.passage == link.passage;
                let is_against = |rung: &Rung| rung.is_back != link.is_back;
                let is_next = (ladders.next.iter())
                    .find(|(passage, ..)| *passage == link.passage)
                    .is_none_or(|(_, who, _)| *who == self.entity);
                if !is_next || ladders.busy.iter().filter(own).any(is_against) {
                    // Whoever comes the other way has to get past.
                    let ahead = rise.with_y(0.0).normalize_or_zero();
                    let aside = Quat::from_rotation_y(-1.6) * ahead - ahead;
                    self.go(link.from + aside * (self.radius * 3.0), self.speed);
                    // To wait is no reason to give up.
                    (self.cross.time, self.cross.held) = (0.0, 0.0);
                    return Next::Goes;
                }
                let is_far = |rung: &Rung| (rung.at - self.feet.local.y).abs() > RUNG;
                let is_free = ladders.busy.iter().filter(own).all(is_far);
                if self.pass(link.from, self.speed) < NEAR && is_free {
                    ladders.busy.push(Rung {
                        passage: link.passage,
                        is_back: link.is_back,
                        at: self.feet.local.y,
                    });
                    let next = if is_up { Stage::Act } else { Stage::Leave };
                    self.cross.turn(next);
                } else if !is_free {
                    (self.cross.time, self.cross.held) = (0.0, 0.0);
                }
                Next::Goes
            }
            Stage::Leave => {
                // Over the edge, at the height at which it is.
                let far = self.go(link.to, self.speed.min(2.5));
                self.walk.climb(0.0);
                if far > NEAR {
                    return Next::Goes;
                }
                if is_up {
                    return Next::Done;
                }
                self.cross.turn(Stage::Act);
                Next::Goes
            }
            _ if is_up => {
                self.walk
                    .climb(speed.min(((OVER - high.y) / self.delta).max(0.0)));
                self.go(link.from, 0.5);
                if high.y >= OVER * 0.8 {
                    self.cross.turn(Stage::Leave);
                } else if self.cross.time > rise.y / speed + 4.0 {
                    return Next::Fails;
                }
                Next::Goes
            }
            _ => {
                self.go(link.to, 0.5);
                if high.y < 0.05 || (self.is_down() && self.cross.time > 0.2) {
                    return Next::Done;
                }
                self.walk.climb(-speed);
                if self.cross.time > -rise.y / speed + 4.0 {
                    return Next::Fails;
                }
                Next::Goes
            }
        }
    }

    fn door(&mut self) -> Next {
        let link = self.cross.link;
        if self.cross.stage == Stage::Leave {
            let far = self.pass(link.to, self.speed);
            return if far < NEAR * 3.0 {
                Next::Done
            } else if self.cross.time > 6.0 {
                Next::Fails
            } else {
                Next::Goes
            };
        }
        self.cross.stage = Stage::Wait;
        let up = Vec3::Y * (self.height * 0.5);
        let way = link.to - self.feet;
        let look = Look {
            only_still: true,
            ..Look::default()
        };
        let from = self.feet + up;
        let hit = (self.physics).ball_ray(from, self.radius * 0.8, way, way.length(), &look);
        if hit.is_none() {
            self.cross.turn(Stage::Leave);
            return Next::Goes;
        }
        self.walk.velocity = Vec3::ZERO;
        self.call(link.to);
        if self.cross.time > DOOR {
            Next::Shut
        } else {
            Next::Goes
        }
    }

    fn lift(&mut self) -> Next {
        let link = self.cross.link;
        let Some([low, high]) = self.physics.bounds(link.object) else {
            return Next::Shut;
        };
        let middle = low + (high - low) * 0.5;
        let half = (high - low) * 0.5;
        // Seen from the floor from which it starts.
        let top = (high - link.from).y;
        let is_still = (top - self.cross.top).abs() < 1e-3;
        self.cross.top = top;
        let is_at = |floor: Position| is_still && (high - floor).y.abs() < 0.3;
        let aside = (self.place - middle).with_y(0.0).abs();
        let is_on = |less: f32| aside.x < half.x - less && aside.z < half.z - less;
        let is_near = aside.x < half.x + 3.0 && aside.z < half.z + 3.0;
        // Not all stand in its middle.
        let (sin, cos) = (self.entity.index_u32() as f32 * 2.4).sin_cos();
        let room = (half.with_y(0.0) - Vec3::splat(self.radius + 0.1)).max(Vec3::ZERO);
        let spot = middle + Vec3::new(cos * room.x, 0.0, sin * room.z) * 0.7;
        match self.cross.stage {
            Stage::Begin | Stage::Wait => {
                self.cross.stage = Stage::Wait;
                if (self.feet - link.from).y.abs() > 1.0 {
                    // Somebody has pushed it over the edge.
                    return Next::Fails;
                }
                if is_at(link.from) && is_near {
                    self.cross.turn(Stage::Enter);
                    return Next::Goes;
                }
                // Those who get off have to get past.
                let right = Quat::from_rotation_y(-1.6)
                    * (link.to - link.from).with_y(0.0).normalize_or_zero();
                self.go(link.from + right * (self.radius * 2.5), self.speed);
                self.cross.held = 0.0;
                self.call(link.from);
            }
            Stage::Enter => {
                if (high - self.feet).y.abs() > 0.6 {
                    self.cross.turn(Stage::Wait);
                } else if self.pass(spot, self.speed) < NEAR
                    || (is_on(self.radius) && self.cross.time > 2.5)
                {
                    self.cross.turn(Stage::Ride);
                } else if self.cross.time > 5.0 {
                    // It is full.
                    return Next::Fails;
                }
                return Next::Goes;
            }
            Stage::Ride | Stage::Act => {
                self.walk.velocity = Vec3::ZERO;
                if is_at(link.to) {
                    self.cross.turn(Stage::Leave);
                    return Next::Goes;
                }
                if !is_on(0.0) {
                    return Next::Fails;
                }
                self.call(link.to);
            }
            Stage::Leave => {
                if self.pass(link.to, self.speed) < NEAR * 3.0 {
                    return Next::Done;
                }
                if (self.feet - link.to).y.abs() > 0.6 {
                    self.cross.turn(Stage::Ride);
                } else if self.cross.time > 8.0 {
                    return Next::Fails;
                }
                return Next::Goes;
            }
        }
        if self.cross.time > LIFT {
            Next::Shut
        } else {
            Next::Goes
        }
    }
}

pub(crate) fn cross(
    mut paths: ResMut<Paths>,
    physics: Res<Physics>,
    mut walkers: Query<Crossing>,
    time: Res<TickTime>,
    mut ladders: Local<Ladders>,
) {
    let delta = time.delta.as_secs_f32();
    if delta <= 0.0 {
        return;
    }
    ladders.look(&walkers);
    for (entity, trip, mut way, mut walk, footing, character, sector, transform) in &mut walkers {
        if way.walk.cross.is_none() {
            continue;
        }
        let way = way.bypass_change_detection();
        let Some(mut cross) = way.walk.cross else {
            continue;
        };
        let place = Position::new(*sector, transform.translation);
        let gravity = -physics.gravity.y * character.gravity;
        let how = cross.link.how;
        let before = cross.stage;
        let mut step = Step {
            entity,
            physics: &physics,
            walk: walk.bypass_change_detection(),
            footing,
            cross: &mut cross,
            calls: &mut paths.calls,
            place,
            feet: place + Vec3::Y * -way.walk.leg,
            radius: way.walk.radius,
            height: way.walk.size.map_or(1.8, |s| f32::from(s.height) / 100.0),
            speed: trip.speed.max(0.5),
            gravity: gravity.max(0.1),
            delta,
        };
        let mut next = match how {
            How::Jump => step.jump(),
            How::Drop => step.fall(),
            How::Climb => step.climb(&mut ladders),
            How::Door => step.door(),
            How::Lift => step.lift(),
        };
        if cross.stage == before {
            cross.time += delta;
        }
        let is_early = cross.stage == Stage::Begin && cross.time > 4.0;
        let is_lost = matches!(how, How::Jump | How::Drop) && cross.time > 10.0;
        if is_early || is_lost {
            next = Next::Fails;
        }
        match next {
            Next::Goes => {
                way.walk.cross = Some(cross);
                continue;
            }
            Next::Done => way.walk.look_again(),
            Next::Fails => {
                way.walk.look_again();
                walk.velocity = Vec3::ZERO;
            }
            Next::Shut => {
                way.walk.look_again();
                stop(way, &mut walk, Going::NoWay);
                way.walk.wait = AGAIN * 3;
            }
        }
        way.walk.cross = None;
    }
}

/// Tells doors and lifts who waits for them.
pub(crate) fn call(world: &mut World) {
    let calls = std::mem::take(&mut world.resource_mut::<Paths>().calls);
    if calls.is_empty() && world.resource::<Calls>().0.is_empty() {
        return;
    }
    for (object, wanted) in &calls {
        tell(world, Some(*object), *wanted);
    }
    world.resource_mut::<Calls>().0 = calls;
}
