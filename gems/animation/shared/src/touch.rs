//! The world touches the body: feet on uneven ground, eyes on somebody, and hands at places.

use ae_gem_physics::{Look, Physics};
use astra_engine::prelude::*;

use crate::limb::{reach, seen};
use crate::{Limb, Motions, Spot};

/// Bends a pose that stands into one that crouches, with the feet where they are. This is how
/// somebody gets up from the ground: with 1 as deep as it goes, with 0 not at all.
pub(crate) fn crouch(motions: &Motions, pose: &mut [Spot], much: f32) {
    let build = &motions.build;
    let (Some(hips), [Some(left), Some(right)]) = (build.hips, build.legs) else {
        return;
    };
    let feet = [left, right].map(|leg| spot(pose, motions, leg.end).translation);
    let leg = [left.upper, left.lower, left.end].map(|j| spot(pose, motions, j).translation);
    let long = leg[0].distance(leg[1]) + leg[1].distance(leg[2]);
    let above = motions.joints[hips].parent;
    let above = above.map_or(Spot::IDENTITY, |a| spot(pose, motions, a));
    let way = Vec3::new(0.0, -0.55, 0.12) * long * much;
    pose[hips].translation += above.rotation.inverse() * way / above.scale.max(1e-6);
    if let Some(&first) = build.spine.first() {
        let lean = Quat::from_rotation_x(-0.8 * much);
        let now = spot(pose, motions, first).rotation;
        set_turn(pose, motions, first, lean * now);
    }
    for (leg, foot) in [left, right].into_iter().zip(feet) {
        bring(pose, motions, leg, foot, Vec3::NEG_Z);
    }
}

/// Changes a pose until nothing of it is under the ground, which is at 0. Legs bend for that.
pub(crate) fn above_ground(motions: &Motions, pose: &mut [Spot]) {
    let build = &motions.build;
    let Some(hips) = build.hips else { return };
    let high = |pose: &[Spot], joint: usize| spot(pose, motions, joint).translation.y;
    let limbs = build.legs.iter().chain(&build.arms).flatten();
    let low = limbs.map(|limb| high(pose, limb.lower) - 0.04);
    let low = low.fold(0.0, f32::min);
    let above = motions.joints[hips].parent;
    let above = above.map_or(Spot::IDENTITY, |a| spot(pose, motions, a));
    let way = above.rotation.inverse() * Vec3::Y * -low / above.scale.max(1e-6);
    pose[hips].translation += way;
    for (leg, toes) in build.legs.iter().zip(build.toes) {
        let Some(leg) = *leg else { continue };
        let foot = spot(pose, motions, leg.end).translation;
        // The joint of a foot is over its sole.
        let sole = at_rest(motions, leg.end).translation.y.max(0.0);
        let toes = toes.map_or(0.0, |toes| high(pose, toes) - 0.01);
        let low = (foot.y - sole).min(toes);
        if low < 0.0 {
            // The knee goes on to where it is bent already.
            let knee = spot(pose, motions, leg.lower).translation;
            let hip = spot(pose, motions, leg.upper).translation;
            let bends = knee - (hip + foot) * 0.5 + Vec3::new(0.0, 0.05, -0.05);
            bring(pose, motions, leg, foot - Vec3::Y * low, bends);
        }
    }
}

/// Something to look at or to reach for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Goal {
    /// A place in the world.
    Place(Position),
    /// An entity, and a place seen from it in its own units. It is followed when it moves.
    Thing(Entity, Vec3),
}

impl From<Position> for Goal {
    fn from(place: Position) -> Self {
        Self::Place(place)
    }
}

impl From<Entity> for Goal {
    fn from(entity: Entity) -> Self {
        Self::Thing(entity, Vec3::ZERO)
    }
}

/// What the touches of a tick can ask.
pub(crate) struct Around<'a> {
    pub physics: Option<&'a Physics>,
    /// Where an entity is.
    pub place: &'a (dyn Fn(Entity) -> Option<(Position, Transform)> + Sync),
    pub here: Position,
    pub transform: Transform,
    pub tick: f32,
    /// Where the air goes, in m/s in the world.
    pub wind: Vec3,
    /// Counts the ticks, and begins somewhere else for each entity.
    pub turn: u64,
}

impl Around<'_> {
    pub fn outside(&self, place: Vec3) -> Position {
        self.here + self.transform.rotation * (place * self.transform.scale)
    }

    pub fn inside(&self, place: Position) -> Vec3 {
        self.transform.rotation.inverse() * (place - self.here) / self.transform.scale
    }

    fn goal(&self, goal: Goal) -> Option<Vec3> {
        let place = match goal {
            Goal::Place(place) => place,
            Goal::Thing(entity, within) => {
                let (place, transform) = (self.place)(entity)?;
                place + transform.rotation * (within * transform.scale)
            }
        };
        Some(self.inside(place)).filter(|p| p.is_finite())
    }

    /// How a goal is turned, seen from the model.
    fn goal_turn(&self, goal: Goal) -> Option<Quat> {
        let turn = match goal {
            Goal::Place(_) => Quat::IDENTITY,
            Goal::Thing(entity, _) => (self.place)(entity)?.1.rotation,
        };
        Some(self.transform.rotation.inverse() * turn)
    }

    /// How high the ground is over a place, seen from the model, and the way out of it.
    fn ground(&self, x: f32, z: f32) -> Option<(f32, Vec3)> {
        let from = self.outside(Vec3::new(x, STEP, z));
        let look = Look {
            only_still: true,
            ..Look::default()
        };
        let far = (STEP + DROP) * self.transform.scale.y.abs();
        let hit = self.physics?.ray(from, Vec3::NEG_Y, far, &look)?;
        let normal = self.transform.rotation.inverse() * hit.normal;
        // Walls and what the ray began in are no ground.
        (normal.y > 0.5).then(|| (self.inside(hit.place).y, normal))
    }

    /// How much of the way a thing goes in this tick that goes `speed` ways in a second.
    pub fn ease(&self, speed: f32) -> f32 {
        1.0 - (-speed * self.tick).exp()
    }
}

/// How far up a foot looks for ground, and how far down, in metres of the model.
const STEP: f32 = 0.55;
const DROP: f32 = 0.55;
/// Ground that is further down than this under the middle means that it is in the air.
const AIR: f32 = 0.4;

#[derive(Clone, Copy, Debug)]
struct Feet {
    /// How high the joints of the feet are when it stands.
    soles: [f32; 2],
    /// How much higher the ground is under each foot than under the model.
    down: [f32; 2],
    normals: [Vec3; 2],
    /// How much higher the hips are than in the movement.
    hips: f32,
    weight: f32,
    is_new: bool,
}

#[derive(Clone, Copy, Debug)]
struct Eyes {
    goal: Option<Goal>,
    /// How the head is turned at rest, backwards.
    rest: Quat,
    /// To the left and up, in radians.
    way: Vec2,
    weight: f32,
}

#[derive(Clone, Copy, Debug)]
struct Hand {
    goal: Goal,
    /// How it is turned there, seen from the goal, if that matters.
    turned: Option<Quat>,
    /// The last place and turn, for when the goal is gone.
    place: Vec3,
    turn: Quat,
    weight: f32,
    is_ending: bool,
}

/// Everything that touches one figure.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Touches {
    feet: Option<Feet>,
    eyes: Option<Eyes>,
    /// Left and right hand, left and right foot.
    hands: [Option<Hand>; 4],
}

/// Seconds in which a hand comes to its place, or goes back.
const REACH: f32 = 0.25;

pub(crate) fn spot(pose: &[Spot], motions: &Motions, joint: usize) -> Spot {
    seen(pose, |j| motions.joints[j].parent, joint)
}

/// Turns a joint as seen from the model.
pub(crate) fn set_turn(pose: &mut [Spot], motions: &Motions, joint: usize, turn: Quat) {
    let above = motions.joints[joint].parent;
    let above = above.map_or(Quat::IDENTITY, |a| spot(pose, motions, a).rotation);
    pose[joint].rotation = (above.inverse() * turn).normalize();
}

/// Brings the end of a limb to a place, and keeps the direction of the end.
pub(crate) fn bring(pose: &mut [Spot], motions: &Motions, limb: Limb, goal: Vec3, bends: Vec3) {
    let all = [limb.upper, limb.lower, limb.end].map(|j| spot(pose, motions, j));
    let turns = reach(all.map(|s| s.translation), goal, bends);
    set_turn(pose, motions, limb.upper, turns[0] * all[0].rotation);
    set_turn(pose, motions, limb.lower, turns[1] * all[1].rotation);
    set_turn(pose, motions, limb.end, all[2].rotation);
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(crate) fn at_rest(motions: &Motions, joint: usize) -> Spot {
    let mut at = motions.joints[joint].rest;
    let mut next = motions.joints[joint].parent;
    while let Some(parent) = next {
        at = motions.joints[parent].rest.around(at);
        next = motions.joints[parent].parent;
    }
    at
}

impl Touches {
    pub fn is_empty(&self) -> bool {
        self.feet.is_none() && self.eyes.is_none() && self.hands.iter().all(Option::is_none)
    }

    pub fn has_feet(&self) -> bool {
        self.feet.is_some()
    }

    /// Puts the feet on the ground, or no longer. False without two legs.
    pub fn set_feet(&mut self, motions: &Motions, is_on: bool) -> bool {
        let [Some(left), Some(right)] = motions.build.legs else {
            return false;
        };
        if !motions.build.has_legs() {
            return false;
        }
        if !is_on {
            self.feet = None;
        } else if self.feet.is_none() {
            self.feet = Some(Feet {
                soles: [left, right].map(|l| at_rest(motions, l.end).translation.y),
                down: [0.0; 2],
                normals: [Vec3::Y; 2],
                hips: 0.0,
                weight: 0.0,
                is_new: true,
            });
        }
        true
    }

    /// Looks at something, or ahead again. False without a head.
    pub fn look(&mut self, motions: &Motions, goal: Option<Goal>) -> bool {
        let Some(head) = motions.build.head else {
            return false;
        };
        match (&mut self.eyes, goal) {
            (Some(eyes), goal) => eyes.goal = goal,
            (eyes, Some(_)) => {
                *eyes = Some(Eyes {
                    goal,
                    rest: at_rest(motions, head).rotation.inverse(),
                    way: Vec2::ZERO,
                    weight: 0.0,
                });
            }
            _ => {}
        }
        true
    }

    /// Reaches for something with a limb, in the order of `hands`, or lets go.
    pub fn reach(&mut self, limb: usize, goal: Option<Goal>, turned: Option<Quat>) -> bool {
        match (&mut self.hands[limb], goal) {
            (Some(hand), None) => hand.is_ending = true,
            (Some(hand), Some(goal)) => {
                (hand.goal, hand.turned, hand.is_ending) = (goal, turned, false);
            }
            (hand, Some(goal)) => {
                *hand = Some(Hand {
                    goal,
                    turned,
                    turn: Quat::IDENTITY,
                    place: Vec3::NAN,
                    weight: 0.0,
                    is_ending: false,
                });
            }
            (None, None) => {}
        }
        true
    }

    /// Changes a pose, each spot seen from the joint above.
    pub fn apply(&mut self, motions: &Motions, pose: &mut [Spot], around: &Around<'_>) {
        if self.is_empty() || around.transform.scale.abs().min_element() < 1e-4 {
            return;
        }
        if let Some(feet) = &mut self.feet {
            feet.apply(motions, pose, around);
        }
        if let Some(eyes) = &mut self.eyes {
            eyes.apply(motions, pose, around);
            if eyes.goal.is_none() && eyes.weight <= 1e-3 {
                self.eyes = None;
            }
        }
        let limbs = motions.build.arms.iter().chain(&motions.build.legs);
        for (i, (hand, arm)) in self.hands.iter_mut().zip(limbs).enumerate() {
            let (Some(own), Some(arm)) = (hand.as_mut(), *arm) else {
                continue;
            };
            // Elbows hang down and to the back, and knees go to the front.
            let bends = if i < 2 {
                Vec3::new(0.0, -1.0, 0.6)
            } else {
                Vec3::NEG_Z
            };
            own.apply(motions, (arm, bends), pose, around);
            if own.is_ending && own.weight <= 0.0 {
                *hand = None;
            }
        }
    }
}

impl Feet {
    fn apply(&mut self, motions: &Motions, pose: &mut [Spot], around: &Around<'_>) {
        let (Some(hips), [Some(left), Some(right)]) = (motions.build.hips, motions.build.legs)
        else {
            return;
        };
        let legs = [left, right];
        let is_down = around.ground(0.0, 0.0).is_some_and(|(y, _)| y > -AIR);
        let feet = legs.map(|leg| spot(pose, motions, leg.end));
        let ease = if self.is_new { 1.0 } else { around.ease(18.0) };
        for (i, foot) in feet.iter().enumerate() {
            let at = foot.translation;
            let ground = is_down.then(|| around.ground(at.x, at.z)).flatten();
            // Over an edge a foot stays as high as the others.
            let (mut y, normal) = ground.unwrap_or((0.0, Vec3::Y));
            // The toes may already be over the next step.
            if let Some(toes) = motions.build.toes[i].filter(|_| ground.is_some()) {
                let toes = spot(pose, motions, toes).translation;
                let way = (toes - at).with_y(0.0) * 1.5;
                let (x, z) = (at.x + way.x, at.z + way.z);
                if let Some((there, _)) = around.ground(x, z) {
                    let should = y - (normal.x * way.x + normal.z * way.z) / normal.y;
                    if there - should > 0.04 {
                        y += there - should;
                    }
                }
            }
            self.down[i] += (y - self.down[i]) * ease;
            self.normals[i] = self.normals[i].lerp(normal, ease).normalize_or(Vec3::Y);
        }
        let weight = if is_down { 1.0 } else { 0.0 };
        self.weight += (weight - self.weight) * if self.is_new { 1.0 } else { around.ease(12.0) };
        let is_new = std::mem::take(&mut self.is_new);
        let down = self.down.map(|d| d * self.weight);
        let is_flat = down.iter().all(|d| d.abs() < 1e-3);
        let is_flat = is_flat && self.hips.abs() < 1e-3;
        if is_flat && self.normals.iter().all(|n| n.y > 0.9999) {
            self.hips = 0.0;
            return;
        }
        // The hips go down only as far as the legs need, or people would climb stairs on their
        // knees. They go up if there is ground under both feet that is higher.
        let mut wish = down[0].min(down[1]).max(0.0);
        for (i, leg) in legs.into_iter().enumerate() {
            let [hip, knee] = [leg.upper, leg.lower].map(|j| spot(pose, motions, j).translation);
            let foot = feet[i].translation;
            let long = hip.distance(knee) + knee.distance(foot);
            // A leg that is stretched all the way looks stiff.
            let most = (long * 0.97).max(hip.distance(foot));
            let goal = foot + Vec3::Y * down[i];
            let aside = (hip - goal).with_y(0.0).length();
            let high = (most * most - aside * aside).max(0.0).sqrt();
            wish = wish.min(goal.y + high - hip.y);
        }
        let wish = wish.clamp(-DROP, STEP * 0.5);
        self.hips += (wish - self.hips) * if is_new { 1.0 } else { around.ease(14.0) };
        let lower = self.hips;
        let above = motions.joints[hips].parent;
        let above = above.map_or(Spot::IDENTITY, |a| spot(pose, motions, a));
        let way = above.rotation.inverse() * Vec3::Y * lower / above.scale.max(1e-6);
        pose[hips].translation += way;
        for (i, leg) in legs.into_iter().enumerate() {
            let foot = feet[i];
            let goal = foot.translation + Vec3::Y * down[i];
            bring(pose, motions, leg, goal, Vec3::NEG_Z);
            // A foot in the air does not care how steep the ground is.
            let high = (foot.translation.y - self.soles[i]).max(0.0);
            let much = self.weight * (1.0 - smooth(high / 0.15));
            let tilt = Quat::from_rotation_arc(Vec3::Y, self.normals[i]);
            let tilt = Quat::IDENTITY.slerp(tilt, much);
            set_turn(pose, motions, leg.end, tilt * foot.rotation);
        }
    }
}

impl Eyes {
    fn apply(&mut self, motions: &Motions, pose: &mut [Spot], around: &Around<'_>) {
        let build = &motions.build;
        let Some(head) = build.head else { return };
        let now = spot(pose, motions, head);
        let ahead = now.rotation * self.rest * Vec3::NEG_Z;
        let angles = |way: Vec3| {
            let way = way.normalize_or(Vec3::NEG_Z);
            Vec2::new(f32::atan2(-way.x, -way.z), way.y.clamp(-1.0, 1.0).asin())
        };
        let goal = self.goal.and_then(|g| around.goal(g));
        let wish = goal.map(|goal| angles(goal - now.translation));
        // Nobody turns the head to see what is behind.
        let wish = wish.filter(|w| w.x.abs() < 2.0);
        let limit = Vec2::new(1.2, 0.7);
        if let Some(wish) = wish {
            let wish = wish.clamp(-limit, limit);
            if self.weight < 1e-3 {
                self.way = angles(ahead).clamp(-limit, limit);
            }
            self.way += (wish - self.way) * around.ease(9.0);
        }
        let weight = if wish.is_some() { 1.0 } else { 0.0 };
        self.weight += (weight - self.weight) * around.ease(6.0);
        if self.weight < 1e-3 {
            return;
        }
        let (sin, cos) = self.way.x.sin_cos();
        let (up, flat) = self.way.y.sin_cos();
        let to = Vec3::new(-sin * flat, up, -cos * flat);
        let turn = Quat::from_rotation_arc(ahead.normalize_or(to), to);
        let turn = Quat::IDENTITY.slerp(turn, self.weight);
        // The chest and the neck help.
        let parts = [
            (build.spine.last().copied(), 0.2),
            (build.neck, 0.3),
            (Some(head), 0.5),
        ];
        let whole: f32 = parts.iter().filter(|(j, _)| j.is_some()).map(|p| p.1).sum();
        for (joint, share) in parts {
            if let Some(joint) = joint {
                let part = Quat::IDENTITY.slerp(turn, share / whole);
                let now = spot(pose, motions, joint).rotation;
                set_turn(pose, motions, joint, part * now);
            }
        }
    }
}

impl Hand {
    fn apply(
        &mut self,
        motions: &Motions,
        (arm, bends): (Limb, Vec3),
        pose: &mut [Spot],
        around: &Around<'_>,
    ) {
        if let Some(turned) = self.turned
            && let Some(turn) = around.goal_turn(self.goal)
        {
            self.turn = turn * turned;
        }
        match around.goal(self.goal) {
            Some(place) => self.place = place,
            None => self.is_ending = true,
        }
        let step = around.tick / REACH;
        let step = if self.is_ending { -step } else { step };
        self.weight = (self.weight + step).clamp(0.0, 1.0);
        if self.weight <= 0.0 || !self.place.is_finite() {
            return;
        }
        let now = spot(pose, motions, arm.end);
        let goal = now.translation.lerp(self.place, smooth(self.weight));
        bring(pose, motions, arm, goal, bends);
        if self.turned.is_some() {
            let turn = now.rotation.slerp(self.turn, smooth(self.weight));
            set_turn(pose, motions, arm.end, turn);
        }
    }
}

/// On an entity that is held by a joint of a character, such as a sword in a hand. It goes
/// where the joint goes, and keeps its own size.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Held {
    /// The character.
    pub by: Entity,
    /// The number of the joint.
    pub joint: usize,
    /// Where it is, seen from the joint, in metres of the model.
    pub place: Vec3,
    /// How it is turned, seen from the joint.
    pub turn: Quat,
}

impl Held {
    /// By a joint, at a place and turned as seen from the model while the model stands as in its
    /// file. None if there is no such joint, see [`Motions::joint`].
    pub fn new(
        by: Entity,
        motions: &Motions,
        joint: &str,
        place: Option<Vec3>,
        turn: Quat,
    ) -> Option<Self> {
        let joint = motions.joint(joint)?;
        let rest = at_rest(motions, joint);
        let back = rest.rotation.inverse();
        let place = place.unwrap_or(rest.translation) - rest.translation;
        Some(Self {
            by,
            joint,
            place: back * place / rest.scale.max(1e-6),
            turn: (back * turn).normalize(),
        })
    }
}

/// A joint after the last tick, seen from the model.
pub(crate) fn joint_spot(
    animator: &crate::Animator,
    figure: Option<&crate::Figure>,
    joint: usize,
    now: f64,
) -> Spot {
    let motions = animator.motions();
    let part = animator.part(now) as f32;
    let of = |joint| match figure {
        Some(figure) => figure.poses()[1][joint],
        None => motions.spot(animator.motion(), joint, part),
    };
    let mut at = of(joint);
    let mut next = motions.joints[joint].parent;
    while let Some(parent) = next {
        at = of(parent).around(at);
        next = motions.joints[parent].parent;
    }
    at
}

type Holder<'a> = (
    &'a crate::Animator,
    Option<&'a mut crate::Figure>,
    &'a Sector,
    &'a Transform,
);

/// Moves what is held to where its joint is.
pub(crate) fn carry(
    time: Res<TickTime>,
    things: Query<(Entity, &Held)>,
    mut holders: Query<Holder<'_>>,
    mut places: Query<(&mut Sector, &mut Transform), Without<crate::Animator>>,
) {
    let now = crate::seconds(&time);
    for (thing, held) in &things {
        let Ok((animator, figure, &sector, transform)) = holders.get_mut(held.by) else {
            continue;
        };
        let motions = animator.motions();
        if held.joint >= motions.joints.len() {
            continue;
        }
        let figure = figure.map(|mut figure| {
            // It has to be right also if nobody sees it.
            figure.bypass_change_detection().keep_pose();
            figure
        });
        let joint = joint_spot(animator, figure.as_deref(), held.joint, now);
        let within = joint.around(Spot {
            rotation: held.turn,
            translation: held.place,
            scale: 1.0,
        });
        let here = Position::new(sector, transform.translation);
        let at = here + transform.rotation * (within.translation * transform.scale);
        let turn = (transform.rotation * within.rotation).normalize();
        if let Ok((mut own_sector, mut own)) = places.get_mut(thing) {
            let new = Transform {
                translation: at.local,
                rotation: turn,
                scale: own.scale,
            };
            if *own != new || *own_sector != at.sector {
                (*own_sector, *own) = (at.sector, new);
            }
        }
    }
}
