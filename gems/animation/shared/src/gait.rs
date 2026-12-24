//! Standing, walking and running by how fast somebody goes.

use astra_engine::prelude::*;

use crate::{Animator, seconds};

/// Chooses between three movements by how fast the entity goes over the ground, and does them as
/// fast as their feet have to be. What it does once goes on until its end.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Goes)]
pub struct Gait {
    /// The numbers of standing, walking and running in the [`Motions`](crate::Motions). Without
    /// one of the last two it takes the other.
    pub motions: [Option<usize>; 3],
}

/// How fast an entity goes over the ground. The gem writes it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Goes {
    /// In metres per second, evened out.
    pub speed: f32,
    before: Option<Position>,
}

/// Seconds to go over from one to the next.
const FADE: f32 = 0.22;
/// A new speed is worth telling from this difference on.
const NEWS: f32 = 0.04;

pub(crate) fn go(
    time: Res<TickTime>,
    mut all: Query<(&Gait, &mut Goes, &mut Animator, &Sector, &Transform)>,
) {
    let (now, tick) = (seconds(&time), time.delta.as_secs_f32());
    for (gait, mut goes, mut animator, &sector, transform) in &mut all {
        let here = Position::new(sector, transform.translation);
        let way = goes.before.map_or(Vec3::ZERO, |before| here - before);
        let mut speed = way.with_y(0.0).length() / tick;
        if speed > 60.0 {
            // It was put somewhere else.
            speed = goes.speed;
        }
        let speed = goes.speed + (speed - goes.speed) * (tick * 12.0).min(1.0);
        let speed = if speed < 0.01 { 0.0 } else { speed };
        if goes.before != Some(here) || goes.speed != speed {
            *goes = Goes {
                speed,
                before: Some(here),
            };
        }
        if !animator.is_loop() {
            continue;
        }
        // A large one takes longer steps.
        let size = transform.scale.y.abs().max(1e-3);
        if let Some((motion, rate)) = choose(gait, &animator, speed / size) {
            let is_other = motion != animator.motion();
            let news = (rate - animator.speed()).abs() > NEWS * animator.speed().abs();
            if is_other {
                animator.go_over(motion, now, rate, FADE);
            } else if news {
                animator.set_speed(rate, now);
            }
        }
    }
}

/// The movement for a speed, and how fast it has to be.
fn choose(gait: &Gait, animator: &Animator, speed: f32) -> Option<(usize, f32)> {
    let [stand, walk, run] = gait.motions;
    let (walk, run) = (walk.or(run), run.or(walk));
    let ground = |motion: Option<usize>, usual: f32| {
        let motion = motion.and_then(|m| animator.motions().all.get(m));
        let speed = motion.map_or(0.0, |m| m.ground_speed);
        if speed > 0.0 { speed } else { usual }
    };
    let (walks, runs) = (ground(walk, 1.4), ground(run, 4.0));
    let now = Some(animator.motion());
    // It takes a little more to change than to stay, or somebody in between would tremble.
    let stay = |is: bool| if is { 0.85 } else { 1.0 };
    let from_walk = walks * 0.12 * stay(now != stand);
    let from_run = (walks * runs).sqrt().max(walks) * stay(run != walk && now == run);
    let (motion, of) = if speed < from_walk || walk.is_none() {
        return Some((stand?, 1.0));
    } else if speed < from_run {
        (walk?, walks)
    } else {
        (run?, runs)
    };
    Some((motion, (speed / of).clamp(0.4, 2.5)))
}
