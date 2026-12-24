//! A character that does what a graph says, worked out on the CPU.

use std::ops::Range;
use std::sync::Arc;

use ae_gem_physics::{Physics, Walk};
use astra_engine::math::Vec4;
use astra_engine::prelude::*;

use crate::choice::{Choice, Moment, foresee};
use crate::graph::{Auto, Check, Mix, Number, Plan, ReadyLayer, ReadyState, Shares};
use crate::plant::Plants;
use crate::touch::{Around, Touches};
use crate::{Animator, Goal, Graph, GraphError, Motions, Spot, seconds};

/// The way over to something else. It goes on from the pose that was shown last.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Fade {
    pub left: f32,
    pub whole: f32,
}

impl Fade {
    pub fn new(seconds: f32) -> Self {
        Self {
            left: seconds,
            whole: seconds,
        }
    }

    /// How much of the rest of the way is gone in this tick.
    pub fn step(&mut self, tick: f32) -> f32 {
        if self.left <= 0.0 {
            return 1.0;
        }
        let was = self.done();
        self.left -= tick;
        ((self.done() - was) / (1.0 - was).max(1e-5)).clamp(0.0, 1.0)
    }

    pub fn done(self) -> f32 {
        let t = 1.0 - (self.left / self.whole).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }
}

/// A pose that was shown, how much it counts, and where it goes.
#[derive(Clone, Debug, Default)]
struct Shown {
    spots: Vec<Spot>,
    weight: f32,
    fade: Fade,
    /// How much of the way to the new pose is gone in this tick.
    share: f32,
}

impl Shown {
    /// Goes on towards a weight.
    fn step(&mut self, weight: f32, tick: f32) {
        let share = self.fade.step(tick);
        // What was not seen need not go over softly. Otherwise the ways of all ticks since the
        // last pose count.
        self.share = if self.weight < 1e-3 {
            1.0
        } else {
            1.0 - (1.0 - self.share) * (1.0 - share)
        };
        self.weight += (weight - self.weight) * share;
    }

    /// Goes on towards a pose.
    fn follow(&mut self, pose: &[Spot]) {
        if self.spots.len() != pose.len() {
            self.spots.clear();
            self.spots.extend_from_slice(pose);
        } else if self.share >= 1.0 {
            self.spots.copy_from_slice(pose);
        } else {
            for (spot, to) in self.spots.iter_mut().zip(pose) {
                *spot = spot.mix(*to, self.share);
            }
        }
        self.share = 0.0;
    }
}

/// What one layer does at the moment.
#[derive(Clone, Debug)]
struct Runs {
    state: usize,
    shares: Shares,
    /// How much of the movement is done, from 0 to 1.
    part: f32,
    /// The same, but it does not begin again at 1.
    done: f32,
    shown: Shown,
    chosen: Option<Chosen>,
}

/// What a state does that chooses by itself.
#[derive(Clone, Copy, Debug)]
struct Chosen {
    moment: Moment,
    /// Seconds since it was asked last whether something else is better.
    since: f32,
    /// Where it wanted to go then.
    wish: Vec2,
}

/// Seconds between two questions, and after a sudden change of the wish.
const ASKS: [f32; 2] = [0.1, 0.034];
/// Seconds to go over to what was chosen.
const SOFT: f32 = 0.28;

/// The least seconds to go back after a movement that was played. A blow comes fast, but an arm
/// that falls as fast looks wrong.
const BACK: f32 = 0.2;

/// A movement over everything else.
#[derive(Clone, Debug)]
struct Over {
    motion: usize,
    joints: Range<usize>,
    speed: f32,
    is_once: bool,
    travels: bool,
    fade: f32,
    is_ending: bool,
    part: f32,
    shown: Shown,
}

/// A movement that is played over whatever a character does, for [`Figure::play`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Play<'a> {
    /// The number of the movement.
    pub motion: usize,
    /// Only this joint and all below it, or everything if it is empty.
    pub joint: &'a str,
    /// 2 is twice as fast, and less than 0 is backwards.
    pub speed: f32,
    /// How many seconds it takes to go over to it. The way back takes as long, but at least a
    /// fifth of a second.
    pub fade: f32,
    /// Ends by itself. Otherwise it goes on until [`Figure::stop`].
    pub is_once: bool,
    /// How far the root goes is told by [`Figure::travel`], and the shape stays.
    pub travels: bool,
}

/// A character with a [`Graph`], or one that does several things at the same time.
///
/// It needs an [`Animator`]. If the graph has no layers, as with [`over`](Self::over), the
/// movement of the `Animator` is what everything else goes over.
#[derive(Component, Clone, Debug)]
#[require(Transform)]
pub struct Figure {
    plan: Arc<Plan>,
    values: Vec<f32>,
    /// A bit for each value.
    fired: u64,
    layers: Vec<Runs>,
    /// The movement of the [`Animator`], if there are no layers.
    base: Shown,
    overs: Vec<Over>,
    before: Option<(Position, f32)>,
    travel: Vec3,
    heard: Vec<Arc<str>>,
    /// The poses after the last two ticks, each spot seen from the joint above.
    poses: [Vec<Spot>; 2],
    /// Room to work in.
    room: Vec<Spot>,
    is_watched: bool,
    /// Every how many ticks there is a new pose, and how many ticks have gone by without one.
    pace: u8,
    skipped: u8,
    /// How many ticks are between the last two poses.
    apart: u8,
    /// The poses are old, and nothing goes on from them.
    is_stale: bool,
    /// Something hangs on a joint, so the pose is needed even if nobody sees it.
    is_held: bool,
    touches: Touches,
    lying: Option<Lying>,
    velocity: Vec3,
    /// How it wants to go, in the world.
    wish: Option<Vec3>,
    plants: Plants,
}

/// The pose of somebody who falls, or gets up from the ground.
#[derive(Clone, Debug)]
struct Lying {
    pose: Vec<Spot>,
    /// Seconds that are left to get up, and how many it takes. None while physics has it.
    up: Option<[f32; 2]>,
}

impl Figure {
    /// One that does what a graph says.
    pub fn new(plan: Arc<Plan>) -> Self {
        let layers = plan.layers.iter().map(|_| Runs {
            state: 0,
            shares: Shares::default(),
            part: 0.0,
            done: 0.0,
            shown: Shown::default(),
            chosen: None,
        });
        let rest: Vec<Spot> = plan.motions.joints.iter().map(|j| j.rest).collect();
        Self {
            values: plan.values.iter().map(|(_, first)| *first).collect(),
            fired: 0,
            layers: layers.collect(),
            base: Shown::default(),
            overs: Vec::new(),
            before: None,
            travel: Vec3::ZERO,
            heard: Vec::new(),
            poses: [rest.clone(), rest.clone()],
            room: rest,
            is_watched: true,
            pace: 1,
            skipped: 0,
            apart: 1,
            is_stale: true,
            is_held: false,
            touches: Touches::default(),
            lying: None,
            velocity: Vec3::ZERO,
            wish: None,
            plants: Plants::default(),
            plan,
        }
    }

    /// One that does what its [`Animator`] says, and has only come to do something else at the
    /// same time.
    pub fn over(motions: Arc<Motions>) -> Self {
        Self::new(Arc::new(Plan::empty(motions)))
    }

    /// The graph, ready for its model.
    pub fn plan(&self) -> &Arc<Plan> {
        &self.plan
    }

    /// Whether it goes over an [`Animator`] and has nothing left to do, so that it can be taken
    /// away.
    pub fn is_done(&self) -> bool {
        self.plan.layers.is_empty()
            && self.overs.is_empty()
            && self.touches.is_empty()
            && self.lying.is_none()
    }

    /// Sets a value of the graph. False if there is none with this name.
    pub fn set(&mut self, name: &str, value: f32) -> bool {
        let Some(place) = self.plan.value(name) else {
            return false;
        };
        if value.is_finite() {
            self.values[place] = value;
        }
        true
    }

    /// A value of the graph, also one of [`Auto`].
    pub fn get(&self, name: &str) -> Option<f32> {
        Some(self.values[self.plan.value(name)?])
    }

    /// Says that something happens now, such as a jump. Ways with [`Test::Fired`] hear it in the
    /// next tick, and it is forgotten after that. False if the graph has no value with this name.
    ///
    /// [`Test::Fired`]: crate::Test::Fired
    pub fn fire(&mut self, name: &str) -> bool {
        let place = self.plan.value(name);
        self.fired |= place.map_or(0, |p| 1 << p);
        place.is_some()
    }

    /// Whether the first layer is in a state that chooses by itself.
    fn chooses(&self) -> bool {
        let state = self.plan.layers.first().zip(self.layers.first());
        state.is_some_and(|(l, r)| matches!(l.states[r.state].mix, Mix::Choose(_)))
    }

    /// The name of the state of a layer. The first one is 0.
    pub fn state(&self, layer: usize) -> Option<&str> {
        let state = self.layers.get(layer)?.state;
        Some(&self.plan.layers[layer].states[state].name)
    }

    /// How much of the movement of a layer is done, from 0 to 1.
    pub fn part(&self, layer: usize) -> Option<f32> {
        Some(self.layers.get(layer)?.part)
    }

    /// Goes to a place in the movement of a layer, from 0 to 1. Ways that wait for it begin to
    /// count from there.
    pub fn seek(&mut self, layer: usize, part: f32) {
        if let Some(runs) = self.layers.get_mut(layer).filter(|_| part.is_finite()) {
            runs.part = part.clamp(0.0, 1.0);
            runs.done = runs.part;
        }
    }

    /// Goes on with another graph, such as the same one after somebody has changed it. Layers go
    /// on in the state with the same name, and values stay as they are. Nothing happens if it is
    /// for another skeleton.
    pub fn change(&mut self, plan: Arc<Plan>) {
        if plan.motions.joints.len() != self.plan.motions.joints.len() {
            return;
        }
        let old = std::mem::replace(self, Self::new(plan));
        for (value, (name, _)) in self.values.iter_mut().zip(&self.plan.values) {
            if let Some(place) = old.plan.value(name) {
                *value = old.values[place];
            }
        }
        let layers = self.plan.layers.iter().zip(&mut self.layers);
        for ((ready, runs), (was, before)) in layers.zip(old.plan.layers.iter().zip(old.layers)) {
            let name = &was.states[before.state].name;
            let state = ready.states.iter().position(|s| s.name == *name);
            let shown = if ready.joints == was.joints {
                before.shown
            } else {
                Shown::default()
            };
            *runs = Runs {
                state: state.unwrap_or(0),
                // They are worked out anew in the next tick.
                shares: Shares::default(),
                part: state.map_or(0.0, |_| before.part),
                done: state.map_or(0.0, |_| before.done),
                shown,
                chosen: None,
            };
        }
        // Movements over it stay only if they are the same ones.
        if Arc::ptr_eq(&self.plan.motions, &old.plan.motions) {
            self.overs = old.overs;
        }
        self.poses = old.poses;
        self.is_stale = old.is_stale;
        (self.pace, self.skipped, self.apart) = (old.pace, old.skipped, old.apart);
        self.before = old.before;
        self.touches = old.touches;
        self.lying = old.lying;
        self.is_watched = old.is_watched;
    }

    /// The movement that is seen most, and how much of it is done, from 0 to 1. It is the last
    /// one that was [played](Self::play), or else that of the first layer. None if it is that of
    /// the [`Animator`].
    pub fn motion(&self) -> Option<(usize, f32)> {
        let over = self.overs.iter().rev().find(|o| !o.is_ending);
        over.map(|o| (o.motion, o.part)).or_else(|| {
            let first = self.layers.first()?;
            Some((first.shares.most()?, first.part))
        })
    }

    /// Whether it does a movement, in any layer or over them.
    pub fn does(&self, motion: usize) -> bool {
        let over = self
            .overs
            .iter()
            .any(|o| o.motion == motion && !o.is_ending);
        let mut layers = self.layers.iter();
        over || layers.any(|l| l.shares.most() == Some(motion))
    }

    /// Does a movement over everything else, or over a part of the body. Another one for the
    /// same part ends. False if there is no such movement or joint.
    pub fn play(&mut self, play: Play<'_>) -> bool {
        let motions = &self.plan.motions;
        let joints = if play.joint.is_empty() {
            Some(0..motions.joints.len())
        } else {
            motions.below(play.joint)
        };
        let Some(joints) = joints.filter(|_| play.motion < motions.all.len()) else {
            return false;
        };
        let speed = if play.speed.is_finite() {
            play.speed
        } else {
            1.0
        };
        let fade = if play.fade.is_finite() {
            play.fade.max(0.0)
        } else {
            0.0
        };
        let same = self.overs.iter().position(|o| o.joints == joints);
        let mut shown = same.map(|i| self.overs.remove(i).shown).unwrap_or_default();
        shown.fade = Fade::new(fade);
        self.overs.push(Over {
            motion: play.motion,
            joints,
            speed,
            is_once: play.is_once,
            travels: play.travels,
            fade,
            is_ending: false,
            part: if speed < 0.0 { 1.0 } else { 0.0 },
            shown,
        });
        true
    }

    /// Lets the movement that was [played](Self::play) last be so many seconds after its beginning,
    /// once it has gone on by a tick.
    pub(crate) fn put_at(&mut self, seconds: f32, tick: f32) {
        let motions = &self.plan.motions;
        let Some(over) = self.overs.iter_mut().rev().find(|o| !o.is_ending) else {
            return;
        };
        let length = motions.all[over.motion].length.max(1e-3);
        let part = ((seconds - tick) * over.speed / length).rem_euclid(1.0);
        if (part - over.part).abs() * length > 0.002 {
            over.part = part;
        }
    }

    /// Ends everything that was [played](Self::play), softly.
    pub fn stop(&mut self) {
        self.overs.iter_mut().for_each(Over::end);
    }

    /// Changes how fast the last movement that was [played](Self::play) is. False if there is
    /// none.
    pub fn set_speed(&mut self, speed: f32) -> bool {
        let last = self.overs.iter_mut().rev().find(|o| !o.is_ending);
        let Some(last) = last.filter(|_| speed.is_finite()) else {
            return false;
        };
        last.speed = speed;
        true
    }

    /// Puts the feet on uneven ground, or no longer. It needs the gem for physics, and the model
    /// two legs, see [`Build`](crate::Build). False if it has none.
    pub fn set_feet(&mut self, is_on: bool) -> bool {
        self.touches.set_feet(&self.plan.motions, is_on)
    }

    /// Whether its feet look for the ground.
    pub fn has_feet(&self) -> bool {
        self.touches.has_feet()
    }

    /// Turns the head to something, with some help of neck and chest, or ahead again with None.
    /// It does not turn to what is behind. False without a head.
    pub fn look_at(&mut self, goal: Option<Goal>) -> bool {
        self.touches.look(&self.plan.motions, goal)
    }

    /// Reaches for something with a hand, or lets go with None. `hand` is the name of its joint,
    /// such as `right hand`. What is too far away is only pointed at. False without such a hand.
    pub fn reach(&mut self, hand: &str, goal: Option<Goal>) -> bool {
        let motions = &self.plan.motions;
        let joint = motions.joint(hand);
        let mut arms = motions.build.arms.iter();
        let arm = arms.position(|a| a.is_some_and(|a| Some(a.end) == joint));
        arm.is_some_and(|arm| self.touches.reach(motions, arm, goal))
    }

    /// How fast it goes, in metres per second in the world.
    pub fn velocity(&self) -> Vec3 {
        self.velocity
    }

    /// Says how fast and where it wants to go, in metres per second in the world, for states that
    /// [choose](crate::Does::Choose) by themselves. The sooner they know, the better they start,
    /// stop and turn. Without it they take the [`Walk`] of the entity or of the one that it is
    /// inside of, or go on as they go.
    pub fn want(&mut self, velocity: Option<Vec3>) {
        self.wish = velocity.filter(|v| v.is_finite());
    }

    /// Whether it falls, lies on the ground or gets up.
    pub fn is_down(&self) -> bool {
        self.lying.is_some()
    }

    /// Takes a pose from physics. With `up` it goes over from there to its movement, in so many
    /// seconds.
    pub(crate) fn lie(&mut self, pose: &[Spot], up: Option<f32>) {
        let lying = self.lying.get_or_insert_with(|| Lying {
            pose: Vec::with_capacity(pose.len()),
            up: None,
        });
        lying.pose.clear();
        lying.pose.extend_from_slice(pose);
        lying.up = up.map(|seconds| [seconds; 2]);
        self.poses[1].clear();
        self.poses[1].extend_from_slice(pose);
    }

    /// Shows a pose and nothing else, each spot seen from the joint above, until
    /// [`let_go`](Self::let_go). That is for tools in which a pose is made.
    pub fn hold(&mut self, pose: &[Spot]) {
        if pose.len() == self.plan.motions.joints.len() {
            self.lie(pose, None);
            // Nothing lies between two ticks.
            self.is_stale = true;
        }
    }

    /// Does again what it did before [`hold`](Self::hold).
    pub fn let_go(&mut self) {
        self.lying = None;
    }

    /// Something that hangs on a joint needs the pose in the next tick.
    pub(crate) fn keep_pose(&mut self) {
        self.is_held = true;
    }

    /// How far the root has gone in the last tick, in metres, seen from the entity, without its
    /// scale. Only movements that travel count.
    pub fn travel(&self) -> Vec3 {
        self.travel
    }

    /// The names of the [moments](crate::Moment) that came in the last tick.
    pub fn heard(&self) -> &[Arc<str>] {
        &self.heard
    }

    /// Whether poses are worked out. Without it only states, moments and ways go on, which costs
    /// very little.
    pub fn is_watched(&self) -> bool {
        self.is_watched
    }

    /// Says whether anybody needs the pose. A server that never asks where a hand is saves most
    /// of the work.
    pub fn set_watched(&mut self, is_watched: bool) {
        self.is_watched = is_watched;
    }

    /// Every how many ticks there is a new pose. 1 is the usual.
    pub fn pace(&self) -> u8 {
        self.pace
    }

    /// Works out poses less often, for somebody who is far away. States, moments and ways go on
    /// in each tick.
    pub fn set_pace(&mut self, pace: u8) {
        self.pace = pace.max(1);
    }

    /// How many ticks have gone by since the last pose, and how many are between it and the one
    /// before. What is shown goes from one to the other in the same time.
    pub fn between(&self) -> [u8; 2] {
        [self.skipped, self.apart]
    }

    /// The last two poses, which are those of the last two ticks unless the [pace](Self::pace)
    /// is slower. Each spot is seen from the joint above.
    pub fn poses(&self) -> [&[Spot]; 2] {
        self.poses.each_ref().map(Vec::as_slice)
    }

    /// The places of all joints after the last tick, seen from the model. `into` is emptied
    /// first.
    pub fn pose(&self, into: &mut Vec<Spot>) {
        into.clear();
        into.extend_from_slice(&self.poses[1]);
        self.plan.motions.stand(into);
    }

    /// How much of each shape of the face is seen in what it does. Also a number that changes with
    /// its states, and the seconds that the last change takes.
    pub(crate) fn shapes(&self, into: &mut [f32]) -> (u64, f32) {
        let all = &self.plan.motions.all;
        let mut put = |motion: usize, part: f32, much: f32| {
            for (shape, curve) in &all[motion].shapes {
                let own = &mut into[*shape];
                *own += (curve.at(part) - *own) * much;
            }
        };
        let (mut key, mut fade) = (0_u64, 0.0_f32);
        for (i, (layer, runs)) in self.plan.layers.iter().zip(&self.layers).enumerate() {
            key = key.wrapping_mul(1009).wrapping_add(runs.state as u64 + 1);
            fade = fade.max(runs.shown.fade.left);
            let much = layer.much.get(&self.values).clamp(0.0, 1.0);
            let much = if i == 0 { 1.0 } else { much };
            // One after the other, so that each has its share of the whole in the end.
            let mut sum = 0.0;
            for (motion, share) in runs.shares.iter() {
                sum += share;
                put(motion, runs.part, much * share / sum.max(1e-6));
            }
        }
        for over in &self.overs {
            put(over.motion, over.part, over.shown.weight);
        }
        (key, fade)
    }

    /// Goes on for one tick.
    fn step(&mut self, animator: &Animator, now: f64, around: &Around<'_>, walk: Option<Vec3>) {
        let tick = around.tick;
        self.look(tick, (around.here, &around.transform));
        let size = around.transform.scale.y.abs().max(1e-3);
        let wish = self.wish.or(walk).map(|wish| {
            let own = around.transform.rotation.inverse() * wish / size;
            Vec2::new(own.x, own.z)
        });
        self.heard.clear();
        self.travel = Vec3::ZERO;
        let plan = Arc::clone(&self.plan);
        for (layer, runs) in plan.layers.iter().zip(&mut self.layers) {
            let context = Context {
                plan: &plan,
                values: &self.values,
                fired: self.fired,
                tick,
                wish,
            };
            runs.step(layer, &context, &mut self.travel, &mut self.heard);
        }
        self.fired = 0;
        for over in &mut self.overs {
            over.step(&plan, tick, &mut self.travel, &mut self.heard);
        }
        self.overs
            .retain(|o| !(o.is_ending && o.shown.fade.left <= 0.0));
        if self.is_watched || std::mem::take(&mut self.is_held) || self.lying.is_some() {
            // Everybody has another turn, so that no tick has to do all of them.
            let is_due = around.turn.is_multiple_of(u64::from(self.pace));
            if is_due || self.is_stale || self.skipped >= self.pace || self.lying.is_some() {
                let apart = self.skipped + 1;
                let around = Around {
                    tick: tick * f32::from(apart),
                    ..*around
                };
                self.work_out(&plan, animator, now, &around);
                (self.skipped, self.apart) = (0, self.pace);
            } else {
                self.skipped += 1;
            }
        } else {
            // It begins without a soft change when somebody looks again.
            let all = self.layers.iter_mut().map(|l| &mut l.shown);
            let all = all.chain(self.overs.iter_mut().map(|o| &mut o.shown));
            all.chain([&mut self.base]).for_each(|s| s.spots.clear());
            self.is_stale = true;
        }
    }

    /// Writes down how it goes.
    fn look(&mut self, tick: f32, (here, transform): (Position, &Transform)) {
        let ahead = transform.rotation * Vec3::NEG_Z;
        let turned = f32::atan2(-ahead.x, -ahead.z);
        if let Some((before, was)) = self.before {
            let way = here - before;
            let speed = way.length() / tick;
            // Otherwise it was put somewhere else.
            if speed < 60.0 {
                self.velocity = way / tick;
                // A large one takes longer steps.
                let size = transform.scale.y.abs().max(1e-3);
                let own = transform.rotation.inverse() * way / (tick * size);
                let flat = way.with_y(0.0).length() / (tick * size);
                let (pi, whole) = (std::f32::consts::PI, std::f32::consts::TAU);
                let turn = (turned - was + pi).rem_euclid(whole) - pi;
                let new = Auto::ALL.map(|auto| match auto {
                    Auto::Speed => flat,
                    Auto::Ahead => -own.z,
                    Auto::Aside => own.x,
                    Auto::Climb => way.y / tick,
                    Auto::Turn => turn.to_degrees() / tick,
                });
                let part = (tick * 12.0).min(1.0);
                for (value, new) in self.values.iter_mut().zip(new) {
                    *value += (new - *value) * part;
                    if value.abs() < 0.01 {
                        *value = 0.0;
                    }
                }
            }
        }
        self.before = Some((here, turned));
    }

    fn work_out(&mut self, plan: &Plan, animator: &Animator, now: f64, around: &Around<'_>) {
        let tick = around.tick;
        let motions = &*plan.motions;
        self.poses.swap(0, 1);
        let pose = &mut self.poses[1];
        let room = &mut self.room;
        pose.clear();
        pose.extend(motions.joints.iter().map(|j| j.rest));
        if plan.layers.is_empty() {
            let (changed, fade) = animator.fade();
            let left = |now: f64| (changed + f64::from(fade) - now) as f32;
            self.base.fade = Fade {
                left: left(now - f64::from(tick)),
                whole: fade,
            };
            self.base.step(1.0, tick);
            motions.sample(animator.motion(), animator.part(now) as f32, room);
            self.base.follow(room);
            pose.copy_from_slice(&self.base.spots);
        }
        for (i, (layer, runs)) in plan.layers.iter().zip(&mut self.layers).enumerate() {
            let state = &layer.states[runs.state];
            let joints = layer.joints.clone();
            let shown = &mut runs.shown;
            // Without a movement the last pose fades out.
            if runs.shares.most().is_some() {
                room.resize(joints.len(), Spot::IDENTITY);
                blend(
                    motions,
                    &runs.shares,
                    runs.part,
                    state.travels,
                    &joints,
                    room,
                );
                if layer.from.is_none() {
                    lift(motions, &runs.shares, runs.part, &joints, room);
                }
                if let (Mix::Choose(choice), Some(chosen)) = (&state.mix, runs.chosen) {
                    choice.bring_back(motions, chosen.moment, room);
                }
                shown.follow(room);
            }
            if shown.spots.len() != joints.len() {
                continue;
            }
            let much = layer.much.get(&self.values).clamp(0.0, 1.0) * shown.weight;
            match &layer.from {
                Some(from) => {
                    let into = &mut pose[joints.clone()];
                    add(into, &shown.spots, &from[joints], much);
                }
                // The whole body has nothing below it to go over from.
                None if i == 0 => cover(motions, pose, &joints, &shown.spots, 1.0),
                None => cover(motions, pose, &joints, &shown.spots, much),
            }
        }
        // Whoever does something else with the whole body has other feet.
        let is_free = self
            .overs
            .iter()
            .all(|o| o.joints.len() < motions.joints.len());
        let chooses = plan
            .layers
            .first()
            .zip(self.layers.first())
            .and_then(|(l, runs)| match (&l.states[runs.state].mix, runs.chosen) {
                (Mix::Choose(choice), Some(chosen)) => Some(choice.stands(chosen.moment)),
                _ => None,
            });
        let stands = chooses.filter(|_| is_free && self.lying.is_none());
        self.plants.apply(motions, pose, stands, around);
        for over in &mut self.overs {
            room.resize(over.joints.len(), Spot::IDENTITY);
            let shares = Shares::one(over.motion);
            blend(
                motions,
                &shares,
                over.part,
                over.travels,
                &over.joints,
                room,
            );
            lift(motions, &shares, over.part, &over.joints, room);
            over.shown.follow(room);
            let (own, much) = (&over.shown.spots, over.shown.weight);
            cover(motions, pose, &over.joints, own, much);
        }
        match &mut self.lying {
            // Physics decides, or did a moment ago.
            Some(lying) if lying.up.is_none() => self.poses[1].copy_from_slice(&lying.pose),
            lying => {
                self.touches.apply(motions, &mut self.poses[1], around);
                if let Some(Lying {
                    pose,
                    up: Some([left, whole]),
                }) = lying
                {
                    *left -= tick;
                    let part = 1.0 - (*left / whole.max(1e-3)).clamp(0.0, 1.0);
                    let ease = |t: f32| {
                        let t = t.clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                    // First the legs come under the body, and then it stands up.
                    crate::touch::crouch(motions, &mut self.poses[1], 1.0 - ease(part * 2.0 - 1.0));
                    let part = ease(part * 1.6);
                    for (spot, from) in self.poses[1].iter_mut().zip(&*pose) {
                        *spot = from.mix(*spot, part);
                    }
                    // Not at the ends, where the poses are right as they are.
                    if part > 0.0 && part < 1.0 {
                        crate::touch::above_ground(motions, &mut self.poses[1]);
                    }
                    if *left <= 0.0 {
                        *lying = None;
                    }
                }
            }
        }
        if std::mem::take(&mut self.is_stale) {
            let [before, after] = &mut self.poses;
            before.clone_from(after);
        }
    }
}

/// Whether some joints are the trunk with all that hangs on it, and not only an arm. A trunk
/// keeps the direction that its own movement gives it. Otherwise it would lean with hips that
/// belong to another one. An arm goes along with the trunk.
fn is_trunk(motions: &Motions, joints: &Range<usize>) -> bool {
    joints.start > 0 && joints.len() * 2 > motions.joints.len()
}

/// How the joint above another one is turned in the model. `turn` gives each its own turn.
fn turn_above(motions: &Motions, joint: usize, turn: impl Fn(usize) -> Quat) -> Quat {
    let mut whole = Quat::IDENTITY;
    let mut next = motions.joints[joint].parent;
    while let Some(parent) = next {
        whole = turn(parent) * whole;
        next = motions.joints[parent].parent;
    }
    whole
}

/// Goes over a part of a pose. The first joint of a trunk is turned as seen from the model.
fn cover(motions: &Motions, pose: &mut [Spot], joints: &Range<usize>, own: &[Spot], much: f32) {
    let Some(&first) = own.first().filter(|_| much > 1e-3) else {
        return;
    };
    let mut first = first;
    if is_trunk(motions, joints) {
        let above = turn_above(motions, joints.start, |joint| pose[joint].rotation);
        first.rotation = (above.inverse() * first.rotation).normalize();
    }
    let into = &mut pose[joints.clone()];
    into[0] = into[0].mix(first, much);
    if much >= 0.999 {
        into[1..].copy_from_slice(&own[1..]);
    } else {
        for (spot, to) in into[1..].iter_mut().zip(&own[1..]) {
            *spot = spot.mix(*to, much);
        }
    }
}

/// Turns the first joint of a trunk as seen from the model.
fn lift(motions: &Motions, shares: &Shares, part: f32, joints: &Range<usize>, own: &mut [Spot]) {
    if !is_trunk(motions, joints) {
        return;
    }
    let above = turn_above(motions, joints.start, |joint| {
        let mut spot = [Spot::IDENTITY];
        blend(motions, shares, part, false, &(joint..joint + 1), &mut spot);
        spot[0].rotation
    });
    own[0].rotation = above * own[0].rotation;
}

/// Adds how a pose differs from another.
fn add(into: &mut [Spot], pose: &[Spot], from: &[Spot], much: f32) {
    if much <= 1e-3 {
        return;
    }
    for ((spot, to), from) in into.iter_mut().zip(pose).zip(from) {
        let turn = from.rotation.inverse() * to.rotation;
        let turn = Quat::IDENTITY.lerp(turn, much);
        spot.rotation = (spot.rotation * turn).normalize();
        spot.translation += (to.translation - from.translation) * much;
        spot.scale *= 1.0 + (to.scale / from.scale.max(1e-6) - 1.0) * much;
    }
}

/// Mixes some joints of several movements.
fn blend(
    motions: &Motions,
    shares: &Shares,
    part: f32,
    travels: bool,
    joints: &Range<usize>,
    into: &mut [Spot],
) {
    let mut is_first = true;
    for (number, share) in shares.iter() {
        let motion = &motions.all[number];
        // The turns are added up, and get their length back at the end.
        motion.raw(part, joints.clone(), |i, turn, way, scale| {
            let spot = &mut into[i];
            let (turn, way, scale) = (turn * share, way * share, scale * share);
            let own = Vec4::from(spot.rotation);
            if is_first {
                (spot.translation, spot.scale) = (way, scale);
                spot.rotation = Quat::from_vec4(turn);
            } else {
                let near = if own.dot(turn) < 0.0 { -turn } else { turn };
                spot.rotation = Quat::from_vec4(own + near);
                spot.translation += way;
                spot.scale += scale;
            }
        });
        is_first = false;
        if let Some(root) = motion.root.filter(|r| travels && joints.contains(r)) {
            let (_, own) = carried(
                motions,
                root,
                motions.spot(number, root, 0.0),
                motions.spot(number, root, part),
            );
            into[root - joints.start].translation -= own * share;
        }
    }
    for spot in into.iter_mut() {
        spot.rotation = spot.rotation.normalize();
    }
}

/// How far a joint goes over the ground between two spots: seen from the model, and from the
/// joint above.
fn carried(motions: &Motions, joint: usize, from: Spot, to: Spot) -> (Vec3, Vec3) {
    let mut above = Spot::IDENTITY;
    let mut next = motions.joints[joint].parent;
    while let Some(parent) = next {
        above = motions.joints[parent].rest.around(above);
        next = motions.joints[parent].parent;
    }
    let way = above.rotation * (to.translation - from.translation) * above.scale;
    let way = way.with_y(0.0);
    let own = above.rotation.inverse() * way / above.scale.max(1e-6);
    (way, own)
}

/// How far a movement carries the body between two parts of it. `rounds` is how often it has
/// begun again in between.
fn travelled(motions: &Motions, motion: usize, from: f32, to: f32, rounds: f32) -> Vec3 {
    let Some(root) = motions.all[motion].root else {
        return Vec3::ZERO;
    };
    let at = |part: f32| motions.spot(motion, root, part);
    let way = |a: f32, b: f32| carried(motions, root, at(a), at(b)).0;
    way(from, to) + way(0.0, 1.0) * rounds
}

/// Tells the moments of a movement between two parts of it, and at the second one.
fn hear(plan: &Plan, motion: usize, from: f32, done: f32, heard: &mut Vec<Arc<str>>) {
    let first = plan.events.partition_point(|e| e.0 < motion);
    let own = plan.events[first..].iter().take_while(|e| e.0 == motion);
    for (_, at, name) in own {
        // How often it has come by then, at the beginning and at the end.
        let (a, b) = (from - at, from + done - at);
        if a.floor() != b.floor() {
            heard.push(Arc::clone(name));
        }
    }
}

struct Context<'a> {
    plan: &'a Plan,
    values: &'a [f32],
    fired: u64,
    tick: f32,
    /// Where it wants to go, seen from itself, and with a size of 1.
    wish: Option<Vec2>,
}

impl Context<'_> {
    fn is_so(&self, check: &Check) -> bool {
        match *check {
            Check::Above(value, than) => self.values[value] > than,
            Check::Below(value, than) => self.values[value] < than,
            Check::On(value) => self.values[value] != 0.0,
            Check::Off(value) => self.values[value] == 0.0,
            Check::Fired(value) => self.fired & (1 << value) != 0,
        }
    }

    /// How many times a state would be done in a second.
    fn rate(&self, state: &ReadyState, shares: &Shares) -> f32 {
        let all = &self.plan.motions.all;
        let speed = match state.speed {
            Number::Fixed(speed) => speed,
            Number::Value(place) => self.values[place],
        };
        let length = shares.sum(|m| all[m].length).max(1e-3);
        // One that stands does not say how long a step takes.
        let steps = shares.sum(|m| if all[m].ground_speed > 0.0 { 1.0 } else { 0.0 });
        if state.fits && steps > 0.0 {
            let goes = |m: usize| all[m].ground_speed > 0.0;
            let whole = shares.sum(|m| if goes(m) { all[m].length } else { 0.0 }) / steps;
            let far = shares.sum(|m| all[m].ground_speed * all[m].length);
            let usual = 1.0 / whole.max(1e-3);
            let rate = self.values[0] / far.max(1e-3);
            return speed * rate.clamp(usual * 0.4, usual * 2.5);
        }
        speed / length
    }
}

impl Runs {
    fn step(
        &mut self,
        layer: &ReadyLayer,
        context: &Context<'_>,
        travel: &mut Vec3,
        heard: &mut Vec<Arc<str>>,
    ) {
        let way = layer.ways.iter().find(|way| {
            let from = match &way.from {
                Some(from) => from.contains(&self.state),
                None => way.to != self.state,
            };
            from && way.after.is_none_or(|after| self.done >= after)
                && way.when.iter().all(|check| context.is_so(check))
        });
        if let Some(way) = way {
            // Feet stay in step.
            self.chosen = None;
            let keeps = layer.states[self.state].fits && layer.states[way.to].fits;
            self.state = way.to;
            self.shown.fade = Fade::new(way.fade);
            self.done = 0.0;
            if !keeps {
                self.part = 0.0;
            }
        }
        let state = &layer.states[self.state];
        let plan = context.plan;
        if let Mix::Choose(choice) = &state.mix {
            self.choose(choice, state, context, heard);
            return;
        }
        self.shares = state.mix.shares(context.values);
        let is_there = self.shares.most().is_some();
        let done = if is_there {
            context.rate(state, &self.shares) * context.tick
        } else {
            0.0
        };
        let from = self.part;
        let (to, rounds) = if state.once {
            ((from + done).clamp(0.0, 1.0), 0.0)
        } else {
            let to = from + done;
            (to.rem_euclid(1.0), to.div_euclid(1.0))
        };
        let gone = to + rounds - from;
        self.part = to;
        self.done += done.abs();
        if state.travels {
            for (motion, share) in self.shares.iter() {
                *travel += travelled(&plan.motions, motion, from, to, rounds) * share;
            }
        }
        if let Some(motion) = self.shares.most() {
            hear(plan, motion, from, gone, heard);
        }
        self.shown
            .step(if is_there { 1.0 } else { 0.0 }, context.tick);
    }
}

impl Runs {
    /// Goes on in a movement, and asks some times in a second whether another moment is better.
    fn choose(
        &mut self,
        choice: &Choice,
        state: &ReadyState,
        context: &Context<'_>,
        heard: &mut Vec<Arc<str>>,
    ) {
        let [speed, ahead, aside, _, turn] = [0, 1, 2, 3, 4].map(|i| context.values[i]);
        let now = Vec2::new(aside, -ahead);
        let wish = context.wish.unwrap_or(now);
        let is_first = self.chosen.is_none();
        let mut chosen = self.chosen.unwrap_or(Chosen {
            moment: Moment { piece: 0, at: 0.0 },
            since: 0.0,
            wish,
        });
        chosen.since += context.tick;
        // A little faster or slower, so that the feet do as much as they have to.
        let own = choice.speed(chosen.moment);
        let fits = if own > 0.4 && speed > 0.4 {
            (speed / own).clamp(0.75, 1.5)
        } else {
            1.0
        };
        let rate = state.speed.get(context.values).clamp(0.0, 4.0) * fits;
        let from = choice.motion(chosen.moment);
        let goes_on = choice.go(&mut chosen.moment, rate * context.tick);
        if !is_first {
            let (motion, to) = choice.motion(chosen.moment);
            let gone = (to - from.1).rem_euclid(1.0);
            hear(context.plan, motion, from.1, gone, heard);
            self.done += gone;
        }
        let is_news = chosen.wish.distance(wish) > 0.35 + speed * 0.15;
        let asks = chosen.since >= ASKS[usize::from(is_news)] || is_first || !goes_on;
        if asks {
            let ways = foresee(now, wish, turn.to_radians());
            let before = (!is_first).then_some(chosen.moment);
            if let Some(better) = choice.choose(before, !goes_on || is_first, &ways) {
                chosen.moment = better;
                self.shown.fade = Fade::new(SOFT);
            }
            (chosen.since, chosen.wish) = (0.0, wish);
        }
        let (motion, part) = choice.motion(chosen.moment);
        self.shares = Shares::one(motion);
        self.part = part;
        self.chosen = Some(chosen);
        self.shown.step(1.0, context.tick);
    }
}

impl Over {
    fn end(&mut self) {
        if !self.is_ending {
            self.is_ending = true;
            self.shown.fade = Fade::new(self.fade.max(BACK));
        }
    }

    fn step(&mut self, plan: &Plan, tick: f32, travel: &mut Vec3, heard: &mut Vec<Arc<str>>) {
        let length = plan.motions.all[self.motion].length.max(1e-3);
        let from = self.part;
        let to = from + self.speed * tick / length;
        let (to, rounds) = if self.is_once {
            (to.clamp(0.0, 1.0), 0.0)
        } else {
            (to.rem_euclid(1.0), to.div_euclid(1.0))
        };
        self.part = to;
        if self.travels {
            *travel += travelled(&plan.motions, self.motion, from, to, rounds);
        }
        hear(plan, self.motion, from, to + rounds - from, heard);
        let left = if self.speed < 0.0 { to } else { 1.0 - to };
        // It begins to go back before the end, so that nobody freezes there.
        if self.is_once && left * length <= self.fade.max(BACK) * self.speed.abs() {
            self.end();
        }
        let weight = if self.is_ending { 0.0 } else { 1.0 };
        // The pose is that of one movement from its first tick on. Only its weight goes over,
        // unless another one was there before.
        self.shown.step(weight, tick);
        if self.is_ending {
            self.shown.share = 1.0;
        }
    }
}

type Moving<'a> = (
    Entity,
    &'a mut Figure,
    &'a Animator,
    &'a Sector,
    &'a Transform,
    Option<&'a ChildOf>,
);

/// From so many on, the work is shared between the cores. Handing it out costs more than it
/// saves for fewer, and it is the only thing here that touches the heap.
const MANY: usize = 64;

pub(crate) fn step(
    time: Res<TickTime>,
    physics: Option<Res<Physics>>,
    places: Query<(&Sector, &Transform)>,
    walks: Query<&Walk>,
    mut all: Query<Moving<'_>>,
) {
    let (now, tick) = (seconds(&time), time.delta.as_secs_f32());
    if tick <= 0.0 {
        return;
    }
    let physics = physics.as_deref();
    let place = |entity: Entity| {
        let (sector, transform) = places.get(entity).ok()?;
        Some((Position::new(*sector, transform.translation), *transform))
    };
    let step = |(entity, mut figure, animator, sector, transform, inside): (
        Entity,
        Mut<'_, Figure>,
        &Animator,
        &Sector,
        &Transform,
        Option<&ChildOf>,
    )| {
        let around = Around {
            physics,
            place: &place,
            here: Position::new(*sector, transform.translation),
            transform: *transform,
            tick,
            turn: time.tick + u64::from(entity.index_u32()),
        };
        let own = || walks.get(entity).ok();
        let outer = || walks.get(inside?.parent()).ok();
        let walk = figure.chooses().then(|| own().or_else(outer)).flatten();
        figure.step(animator, now, &around, walk.map(|w| w.velocity));
    };
    if all.iter().len() < MANY {
        all.iter_mut().for_each(step);
    } else {
        all.par_iter_mut().for_each(step);
    }
}

impl Graph {
    /// Makes the graph ready for a model.
    ///
    /// # Errors
    ///
    /// If the graph names something that the model does not have.
    pub fn plan(&self, motions: Arc<Motions>) -> Result<Arc<Plan>, GraphError> {
        Plan::new(self, motions).map(Arc::new)
    }
}
