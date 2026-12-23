//! Waves that run to the shore, break, and run up the beach.
//!
//! The open sea is a sum of waves that lose their height where the water gets shallow. Over the
//! same depths another kind takes their place: one wave after the other, each a formula of the
//! moment and the place. Nothing is stored and nothing is simulated, so all players and the
//! server have the same surf.
//!
//! A wave has a number, and from it its height, its delay and its bends. The bed says how many
//! seconds it still needs to the shore, so it follows the ground by itself. On its way it
//!
//! 1. gets higher as the water gets shallower (Green's law),
//! 2. breaks when it is 0.78 times as high as the water is deep, with a crest that leans
//!    forwards,
//! 3. goes on as a step of white water, which gets lower with the depth,
//! 4. and runs up the beach as a thin sheet, slower and slower, and back.
//!
//! `surf.wgsl` in the client does the same, and a test there compares both.

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::bed::Coast;
use crate::shallow::held;
use crate::waves::sin_cos;
use crate::{Bed, Moment, Sea};

/// The seconds between two waves on average. After 400 of them, time begins again.
const BEAT: f32 = 8.192;
/// For how many seconds a wave lifts and lowers the water at a place, see [`Front::lift`].
const KEPT: f32 = 16.6;
/// How many waves are asked for at a place: the one that comes, and those before.
const FRONTS: usize = 3;
/// The distance between the points that are drawn close to a camera, in metres. A front is not
/// steeper than they can show.
const APART: f32 = 0.5;
/// How many seconds before its time a wave is at the edge of the water. This is what
/// [`still_to_go`] says there.
const EARLY: f32 = 0.25;
/// The foot of the broken front reaches the sand before the crest. At the shore a
/// front is at least 1.6 m long and travels at about 2.2 m/s.
const LEAD: f32 = 0.55;
/// How much deeper it is where waves pile up water, as a part of their height.
const PILED: f32 = 0.3;
/// Thinner water on the beach is only wet sand, in metres.
const THINNEST: f32 = 0.004;

/// The surf that a [`Sea`] sends to its shores.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surf {
    /// How high waves are before they break, in metres. Single ones reach twice as much.
    pub height: f32,
    /// 2π divided by the length of the waves of the open sea with the most energy.
    pub number: f32,
    /// The direction of the wind, 1 long. Shores that it blows to have more surf.
    pub wind: [f32; 2],
}

/// What surf does to the water at a place.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lifted {
    /// How high the water is over its level, with the waves of the open sea.
    pub height: f32,
    /// How far it has moved towards the shore, in metres.
    pub aside: f32,
    /// How much of this place is in the thin water that runs up the beach, from 0 to 1.
    pub sheet: f32,
}

#[derive(Clone, Copy, Default)]
struct Front {
    age: f32,
    landed: f32,
    height: f32,
    before: f32,
    behind: f32,
    broken: f32,
    lean: f32,
    climbs: f32,
    up: f32,
    down: f32,
    range: f32,
    curl: f32,
}

fn chance_of(wave: u32, kind: u32) -> f32 {
    let mut x = (wave.wrapping_add(1).wrapping_mul(0x9E37_79B9))
        .wrapping_add(kind.wrapping_mul(0x7F4A_7C15));
    x = (x ^ (x >> 16)).wrapping_mul(0x85EB_CA6B);
    x = (x ^ (x >> 13)).wrapping_mul(0xC2B2_AE35);
    x ^= x >> 16;
    (x >> 8) as f32 / 16_777_216.0
}

fn speed(depth: f32) -> f32 {
    (9.81 * (depth.max(0.0) + 0.5)).sqrt()
}

fn mix(a: f32, b: f32, part: f32) -> f32 {
    a * (1.0 - part) + b * part
}

fn smoothstep(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The larger of two numbers, without a corner. Then the part of the first one.
fn larger(a: f32, b: f32, soft: f32) -> [f32; 2] {
    let part = (0.5 + 0.5 * (a - b) / soft).clamp(0.0, 1.0);
    [mix(b, a, part) + soft * part * (1.0 - part), part]
}

/// The sine of a part of a full turn.
fn sine_of(turn: f32) -> f32 {
    let part = turn - turn.round();
    sin_cos((f64::from(part) * 4_294_967_296.0) as i64 as u32).0
}

fn still_to_go(coast: &Coast) -> f32 {
    larger(coast.time, 0.0, 1.0)[0]
}

impl Front {
    fn shape(&self, since: f32) -> f32 {
        let is_before = since < 0.0;
        let x = since / if is_before { self.before } else { self.behind };
        let y = 1.0 / (1.0 + x * x);
        y * mix(y, if is_before { y } else { y.sqrt() }, self.broken)
    }

    fn lift(&self, speed: f32, since: f32) -> [f32; 2] {
        let age = since / speed;
        let kept = smoothstep(-5.8, -4.4, age) * (1.0 - smoothstep(9.5, 13.5, age));
        let shape = self.shape(since) * kept;
        // Without this, waves would add water to the sea.
        let mean = (self.before + self.behind) * 0.78 / (speed * KEPT) * (1.0 - 0.6 * self.broken);
        [
            self.height * (shape - mean * kept + self.curl * shape * shape * (shape - 0.75)),
            self.lean * shape * shape * (1.0 + self.curl * (shape - 0.65)),
        ]
    }

    fn climbed(&self) -> f32 {
        if self.landed <= 0.0 {
            return -9.0;
        }
        let takes = if self.landed < self.up {
            self.up
        } else {
            self.down
        };
        let way = (self.landed - self.up) / takes;
        self.climbs * (1.0 - way * way)
    }

    // Speed of the advancing or retreating edge, positive uphill.
    fn velocity(&self, time: f32) -> f32 {
        let takes = if time < self.up { self.up } else { self.down };
        -2.0 * self.range * (time - self.up) / (takes * takes)
    }

    // The high end starts draining first. Farther down the slope the sheet
    // still has to turn. It catches up as the last water runs off the sand.
    fn current(&self, behind: f32) -> f32 {
        // The lag vanishes at the wet edge on both legs. Below sea level
        // follow the waterline, fading out as the sheet rejoins the sea.
        let part = (behind / self.climbs.max(1e-5)).clamp(0.0, 1.0);
        let time = self.landed - 0.24 * self.down * part;
        let phase = (self.landed - self.up) / self.down;
        self.velocity(time) * (1.0 - smoothstep(1.0, 1.2, phase))
    }

    fn sheet(&self, inside: f32) -> f32 {
        if inside <= 0.0 {
            return inside;
        }
        // It comes as thick as the wave was at the water's edge, and gets thinner on the way.
        let gone = (self.landed - self.up).max(0.0) / 3.0;
        let kept = (1.0 - 0.75 * smoothstep(0.0, 1.0, self.landed / self.up)) / (1.0 + gone * gone);
        let thick = (self.climbs * 0.42 * kept + 0.012) * smoothstep(0.0, LEAD, self.landed);
        // The incoming water piles up just behind its leading edge.
        let part = inside / (inside + 0.12 * self.climbs + 0.01);
        thick * part * (1.0 + 1.6 * kept * (1.0 - part))
    }
}

/// The highest water over a place: where its water is at rest, and what moves it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Crest {
    pub(crate) aside: Vec2,
    pub(crate) lifted: Lifted,
}

impl Surf {
    /// The surf of a sea whose waves have this significant height.
    pub(crate) fn new(sea: &Sea, significant: f32) -> Self {
        let wind = Vec2::from(sea.wind);
        let speed = wind.length();
        let speed = if speed.is_finite() {
            speed.min(60.0)
        } else {
            0.0
        };
        // However long a weak wind blows, it makes no high waves.
        let most = 0.0214 * speed * speed;
        let height = (significant * 0.62).min(most).clamp(0.09, 2.6);
        let peak = sea.spectrum().map_or(1.5, |spectrum| spectrum.peak) as f32;
        Self {
            height,
            number: peak * peak / 9.81,
            wind: wind.try_normalize().unwrap_or(Vec2::X).to_array(),
        }
    }

    /// How high the water can be over its level because of surf, in metres.
    pub fn highest(&self) -> f32 {
        self.height * 2.8
    }

    /// How high over the level of the sea the beach gets wet, in metres: as far as the higher
    /// ones of the waves run up.
    pub fn climbs(&self) -> f32 {
        (0.04 + 0.65 * self.height).min(1.5)
    }

    fn front(&self, coast: &Coast, place: Vec2, moment: f64, number: f64) -> Front {
        let wave = (number + 800.0) as u32 % 400;
        let [a, b, c, d] = [0, 1, 2, 3].map(|kind| chance_of(wave, kind));
        let at = place / SECTOR_SIZE;
        let sine = |x: f32, z: f32, turn: f32| sine_of(at.x * x + at.y * z + turn);
        // The short bends belong to the collapsing bore. At greater depths
        // their cross-crest gradients can kick a boat off a storm wave.
        let collapse = if coast.depth < 2.5 {
            (1.0 - smoothstep(0.8, 2.5, coast.depth)) * 0.145 * sine(-49.0, 37.0, b + d)
        } else {
            0.0
        };
        let late = 0.50 * sine(5.0, 3.0, a)
            + 0.34 * sine(-4.0, 9.0, b)
            + 0.17 * sine(17.0, -11.0, c)
            + 0.09 * sine(-23.0, -29.0, d)
            + 0.045 * sine(71.0, -67.0, b + c)
            + 0.075 * sine(93.0, 57.0, a + d)
            + collapse
            + (c - 0.5) * 2.2;
        // The crest is at the edge of the water `EARLY` before its time.
        let crest = ((moment / f64::from(BEAT) - number) * f64::from(BEAT)) as f32 + late;
        let landed = crest + EARLY + LEAD;

        let ends =
            0.36 * sine(7.0, -4.0, d) + 0.30 * sine(6.0, 11.0, a + b) + 0.20 * sine(-19.0, 13.0, c);
        let near = coast.towards.length().min(1.0);
        let with_wind = coast.towards.dot(Vec2::from(self.wind)) / near.max(1e-3);
        let set = 1.0 + 0.3 * sine_of(wave as f32 * 57.0 / 400.0);
        let size =
            self.height * set * (0.62 + 0.55 * a) * (1.0 + ends) * (0.8 + 0.2 * with_wind) * near;

        let held = held(self.number, coast.depth, 1e6);
        let grown = (1.0 - held * held).max(0.0).sqrt();
        let depth = (coast.depth + PILED * self.height).max(0.01);
        let shoal = (2.5 * self.height / depth).sqrt().sqrt().clamp(0.8, 1.4);
        let swell = size * grown * shoal;
        let full = swell / (0.78 * depth);
        let square = full * full;
        let broken = smoothstep(0.8, 1.35, full);
        let lumps = 0.12 * sine(71.0, -67.0, a + d)
            + 0.13 * sine(-103.0, -89.0, c + d)
            + 0.09 * sine(151.0, 197.0, b);
        // A sandbar runs out of depth for a plunging lip. Spread the bore
        // forward as it collapses, before coarse samples can cross each other.
        let plunge = smoothstep(1.15, 2.25, self.height) * smoothstep(1.25, 2.55, coast.depth);
        let spill = 1.0 - plunge;
        let height = swell / (1.0 + square * square).sqrt().sqrt()
            * (1.0 + broken * lumps)
            * (1.0 - 0.24 * spill * broken);
        let tips = smoothstep(0.5, 1.0, full) * (1.0 - 0.6 * smoothstep(1.1, 1.8, full));

        let speed = speed(coast.depth);
        let long = depth * (4.0 * depth / (3.0 * height.max(0.01))).sqrt() * 1.2;
        let long = long.min(speed * 1.5);
        let face = mix(long * (1.0 - 0.4 * tips), height * 0.9 + 0.2, broken);
        // Keep a rounded shoulder across several half-metre grid intervals.
        let before = mix(face, face.max(1.35 + 1.85 * height), spill);
        // At the edge of the water the grid needs more points for a front, or the edge gets teeth.
        let before = before.max(mix(3.2, 1.3, smoothstep(0.0, 0.8, coast.depth)) * APART);
        let climbs = (0.04 + 0.5 * size).min(1.4)
            * near
            * (1.0 + 0.2 * sine(41.0, 23.0, a) + 0.12 * sine(-67.0, 61.0, d) + 0.45 * lumps);
        // The smoothed grade resists changes at triangle boundaries. Limit
        // excursion on almost level ground where the local tangent runs out.
        let grade = (-coast.slope.dot(coast.towards) / near.max(1e-3)).clamp(0.035, 0.22);
        let steep = smoothstep(0.035, 0.15, grade);
        let up = (2.5 + 1.7 * climbs.max(0.0).sqrt()) * mix(1.08, 0.85, steep);
        let down = up * mix(1.57, 1.20, steep);
        let range = (climbs / grade).min(1.9 * up);
        // A spilling crest spreads along its back. A plunging one throws a
        // compact lip ahead of its face before it collapses into the bore.
        let curl = smoothstep(0.68, 1.08, full)
            * (1.0 - smoothstep(1.1, 1.72, full))
            * mix(0.25, 1.0, steep)
            * plunge;
        // On the beach the wave goes on, and is later the higher a place is.
        let higher = (-coast.depth).max(0.0) / climbs.max(0.05);
        let age = crest + still_to_go(coast) - 0.5 * up * higher.min(1.0);
        Front {
            age,
            landed,
            height,
            before,
            behind: mix(long, speed * 1.5, broken).max(1.3 * APART),
            broken,
            lean: (tips * height * (mix(0.23, 0.9, plunge) + 0.22 * curl))
                .min((mix(0.14, 0.6, plunge) + 0.14 * curl) * before)
                * smoothstep(0.0, 0.8, coast.depth),
            climbs,
            up,
            down,
            range,
            curl,
        }
    }

    /// What surf does to the water that is at rest at a place. `coast` is from
    /// [`Bed::coast`], and `sea` how high the waves of the open sea lift the water there.
    ///
    /// On the beach the height is that of the thin water that runs up there, or somewhere in
    /// the ground if there is none.
    pub fn lift(&self, coast: &Coast, place: Position, moment: Moment, sea: f32) -> Lifted {
        self.with_wash(coast, place, moment, sea).0
    }

    /// Surface, horizontal sheet velocity (m/s) and the fraction of a
    /// full film. Interpolate smoothly back to the sea as the sheet ends.
    pub(crate) fn with_wash(
        &self,
        coast: &Coast,
        place: Position,
        moment: Moment,
        sea: f32,
    ) -> (Lifted, Vec2, f32) {
        let mut out = Lifted {
            height: sea,
            aside: 0.0,
            sheet: 0.0,
        };
        if !self.is_at(coast) {
            return (out, Vec2::ZERO, 0.0);
        }
        let now = moment.seconds();
        let last = ((now + f64::from(still_to_go(coast))) / f64::from(BEAT)).floor();
        let at = Vec2::new(place.local.x, place.local.z);
        let speed = speed(coast.depth);
        let mut sheet = -9.0_f32;
        let mut discharge = Vec2::ZERO;
        let mut thickness = 0.0;
        for i in 0..FRONTS {
            let front = self.front(coast, at, now, last + 1.0 - i as f64);
            let [height, aside] = front.lift(speed, front.age * speed);
            out.height += height;
            out.aside += aside;
            if coast.depth < 0.5 {
                let edge = front.climbed();
                let h = front.sheet(edge + coast.depth);
                sheet = sheet.max(h);
                if h > 0.0 {
                    let speed = front.current(edge + coast.depth.min(0.0));
                    let ahead = coast.towards.normalize_or_zero();
                    let direction = if speed >= 0.0 {
                        ahead
                    } else {
                        // The direction of increasing depth points downhill.
                        // A flat bed has no preferred drainage direction.
                        let grade = -coast.slope.dot(ahead);
                        ahead
                            .lerp(
                                -coast.slope.normalize_or_zero(),
                                smoothstep(0.015, 0.06, grade),
                            )
                            .normalize_or_zero()
                    };
                    discharge += h * speed * direction;
                    thickness += h;
                }
            }
        }
        if coast.depth < 0.5 {
            [out.height, out.sheet] = larger(sheet - coast.depth, out.height, 0.03);
        }
        (
            out,
            discharge / thickness.max(THINNEST),
            (thickness / THINNEST).min(1.0),
        )
    }

    /// The highest water over `position`, if the open sea has moved the water there that is at
    /// rest `back` metres away, and lifts it by `sea`.
    ///
    /// Surf moves water only towards the shore. So this looks at
    /// the water that is at rest a little further out.
    pub(crate) fn over(
        &self,
        bed: &Bed,
        position: Position,
        back: Vec2,
        (level, sea): (f32, f32),
        moment: Moment,
    ) -> Crest {
        let ask = |out: Vec2| {
            let place = position + Vec3::new(out.x, 0.0, out.y);
            let coast = bed.coast(place, level);
            (coast, self.lift(&coast, place, moment, sea))
        };
        let (coast, here) = ask(back);
        let near = coast.towards.length();
        let still = Crest {
            aside: Vec2::ZERO,
            lifted: here,
        };
        // Only waves that are about to break lean, and none over water this deep.
        let furthest = (coast.depth.max(0.0) + 0.5).min(self.height * 2.0) * 1.25;
        if near < 1e-2 || coast.depth > self.height * 6.0 || coast.depth < -0.3 {
            return still;
        }
        let ahead = coast.towards / near;
        // How far water from there goes beyond the place.
        let over = |off: f32| {
            let (_, lifted) = ask(back - ahead * off);
            (lifted.aside - off, lifted)
        };
        const STEPS: usize = 12;
        let mut best: Option<(f32, Lifted)> = None;
        let mut last = (0.0, here.aside);
        for i in 1..=STEPS {
            let off = furthest * i as f32 / STEPS as f32;
            let (miss, _) = over(off);
            if (last.1 >= 0.0) != (miss >= 0.0) {
                let [mut low, mut high] = [last, (off, miss)];
                for k in 0..12 {
                    // The secant is fast, and halves make sure that it ends.
                    let part = if k % 3 == 2 {
                        0.5
                    } else {
                        low.1 / (low.1 - high.1)
                    };
                    let middle = low.0 + (high.0 - low.0) * part.clamp(0.02, 0.98);
                    let (miss, _) = over(middle);
                    if (miss >= 0.0) == (low.1 >= 0.0) {
                        low = (middle, miss);
                    } else {
                        high = (middle, miss);
                    }
                    if miss.abs() < 0.002 {
                        break;
                    }
                }
                let off = if low.1.abs() < high.1.abs() {
                    low.0
                } else {
                    high.0
                };
                let (_, lifted) = over(off);
                if best.is_none_or(|(_, other)| lifted.height > other.height) {
                    best = Some((off, lifted));
                }
            }
            last = (off, miss);
        }
        best.map_or(still, |(off, lifted)| Crest {
            aside: ahead * off,
            lifted,
        })
    }

    /// Whether waves run to the shore here.
    pub(crate) fn is_at(&self, coast: &Coast) -> bool {
        coast.towards.length_squared() > 1e-4 && coast.depth < 60.0 && coast.depth > -2.5
    }

    /// Whether there is water on the beach.
    pub(crate) fn is_wet(&self, coast: &Coast, lifted: &Lifted) -> bool {
        lifted.height + coast.depth > THINNEST
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Bodies, Drift, Hull, Waters, Waves};

    /// A beach that rises towards x, with the water's edge at 0.
    fn beach(wind: f32) -> (Waves, Bed) {
        let sea = Sea {
            wind: [wind, 0.0],
            ..Sea::default()
        };
        let ground = |place: Position| {
            let x = (place - Position::default()).x;
            if x > 0.0 {
                x * 0.06
            } else {
                (x * 0.035).max(-40.0)
            }
        };
        let bed = Bed::cook(Sector::new(-2, -1), [4, 3], 0.0, ground).unwrap();
        (Waves::of(&sea), bed)
    }

    fn at(x: f32, z: f32) -> Position {
        Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
    }

    #[test]
    fn surf_goes_on_when_time_begins_again() {
        let (waves, bed) = beach(12.0);
        let surf = waves.surf();
        for i in 0..400 {
            let place = at(12.0 - i as f32, i as f32 * 1.1 - 200.0);
            let coast = bed.coast(place, 0.0);
            // 2000 parts are 1.5 ms.
            let [a, b] = [Moment(0_u32.wrapping_sub(1_000)), Moment(1_000)]
                .map(|moment| surf.lift(&coast, place, moment, 0.0));
            assert!((a.height - b.height).abs() < 0.03, "{i}: {a:?} {b:?}");
            assert!((a.aside - b.aside).abs() < 0.03, "{i}: {a:?} {b:?}");
        }
    }

    /// Waves neither add water to the sea nor take any away, where they do not break.
    #[test]
    fn surf_keeps_the_level_of_the_sea() {
        for wind in [6.0, 9.0, 16.0] {
            let (waves, bed) = beach(wind);
            let surf = waves.surf();
            for x in [-180.0, -240.0, -320.0] {
                let place = at(x, 40.0);
                let coast = bed.coast(place, 0.0);
                let heights = (0..8_000).map(|i| {
                    let moment = Moment::after(Duration::from_millis(400 * i));
                    surf.lift(&coast, place, moment, 0.0).height
                });
                let mean = heights.sum::<f32>() / 8_000.0;
                assert!(mean.abs() < 0.05 * surf.height, "{wind} {x}: {mean}");
            }
        }
    }

    /// Fronts come into and go out of the few that are looked at, and nobody may see it.
    #[test]
    fn surf_never_jumps() {
        for wind in [3.0, 12.0, 22.0] {
            let (waves, bed) = beach(wind);
            let surf = waves.surf();
            for x in [8.0, 1.0, -3.0, -20.0, -60.0, -150.0] {
                let place = at(x, 40.0);
                let coast = bed.coast(place, 0.0);
                // The largest change from one step to the next, for steps this long.
                let most = |micros: u64| {
                    let height = |i: u64| {
                        let time = Duration::from_micros(50_000_000 + i * micros);
                        // Below the sand nobody sees it.
                        let lifted = surf.lift(&coast, place, Moment::after(time), 0.0);
                        lifted.height.max(-coast.depth)
                    };
                    (0..60_000_000 / micros)
                        .map(|i| (height(i + 1) - height(i)).abs())
                        .fold(0.0, f32::max)
                };
                let (long, short) = (most(4_000), most(1_000));
                // What is smooth changes by a quarter in a quarter of the time.
                assert!(short < long * 0.4 + 1e-3, "{wind} {x}: {long} {short}");
            }
        }
    }

    /// A broken wave on the beach must not turn a grid edge vertical. The
    /// following test covers a plunge farther out, where folds are possible.
    #[test]
    fn shallow_water_spills_without_folding() {
        for wind in [7.0, 12.0, 22.0] {
            let (waves, bed) = beach(wind);
            let surf = waves.surf();
            let mut steepest = 0.0_f32;
            for z in [-13.0, 0.0, 25.0] {
                for i in 1..=60 {
                    let p = at(-0.5 * i as f32, z);
                    let q = p + Vec3::X * APART;
                    let here = bed.coast(p, 0.0);
                    let there = bed.coast(q, 0.0);
                    for tick in 0..320 {
                        let time = Moment::after(Duration::from_millis(tick * 100));
                        let a = surf.lift(&here, p, time, 0.0);
                        let b = surf.lift(&there, q, time, 0.0);
                        let run = APART + b.aside - a.aside;
                        assert!(run > 0.5 * APART, "{wind} m/s, {run} m between grid points");
                        steepest = steepest.max((a.height - b.height) / run);
                    }
                }
            }
            assert!(
                steepest > 0.1 && steepest < 1.0,
                "{wind} m/s, steepest {steepest}"
            );
        }
    }

    /// Where a crest hangs over, the answer is the highest water there.
    #[test]
    fn crests_that_lean_over_are_found() {
        let (waves, bed) = beach(16.0);
        let surf = waves.surf();
        let (mut over, mut leaning) = (0, 0.0_f32);
        for i in 0..300 {
            let moment = Moment::after(Duration::from_millis(100_000 + i * 430));
            let z = i as f32 * 1.7 - 250.0;
            // Where the water comes to that is at rest every 2 cm, on 70 m.
            let lifted: Vec<_> = (0..3_500)
                .map(|k| {
                    let place = at(-90.0 + k as f32 * 0.02, z);
                    let coast = bed.coast(place, 0.0);
                    let lifted = surf.lift(&coast, place, moment, 0.0);
                    (
                        place.local.x + lifted.aside * coast.towards.normalize().x,
                        lifted,
                    )
                })
                .collect();
            // Water that leans over to a place is at rest up to a few metres further out.
            let steepest = lifted[500..]
                .windows(2)
                .min_by(|a, b| (a[1].0 - a[0].0).total_cmp(&(b[1].0 - b[0].0)));
            let there = steepest.unwrap()[0];
            leaning = leaning.max(there.1.aside);
            let x = there.0;
            // At the tip of a crest a few millimetres decide which water is on top, so the answer
            // is one of those within 3 cm.
            let highest = |x: f32| {
                let ways = lifted
                    .windows(2)
                    .filter(|w| (w[0].0 - x) * (w[1].0 - x) <= 0.0);
                let count = ways.clone().count();
                (ways.map(|w| w[0].1.height).fold(f32::MIN, f32::max), count)
            };
            let around: Vec<_> = (-6..=6).map(|k| highest(x + k as f32 * 0.005)).collect();
            over += usize::from(around.iter().any(|a| a.1 > 2));
            let low = around.iter().map(|a| a.0).fold(f32::MAX, f32::min);
            let high = around.iter().map(|a| a.0).fold(f32::MIN, f32::max);
            let found = surf.over(&bed, at(x, z), Vec2::ZERO, (0.0, 0.0), moment);
            let found = found.lifted.height;
            let is_right = found > low - 0.05 && found < high + 0.05;
            assert!(is_right, "{i}: {found}, and not {low} to {high}");
        }
        println!("{over} hang over, {leaning} m at most");
        assert!(over > 20, "{over}");
    }

    #[test]
    fn boats_ride_the_surf() {
        for (wind, x) in [(7.0, -40.0), (12.0, -60.0), (12.0, -110.0), (22.0, -110.0)] {
            let (waves, bed) = beach(wind);
            let bodies = Bodies::default();
            let waters = Waters {
                waves: &waves,
                bed: &bed,
                bodies: &bodies,
            };
            let hull = Hull::block(Vec3::new(2.5, 1.4, 7.0), 0.5).unwrap();
            let mut place = at(x, 0.0);
            let (mut turn, mut drift) = (Quat::IDENTITY, Drift::default());
            let [mut push, mut lean, mut above] = [0.0_f32; 3];
            for tick in 0..2_400_u32 {
                let moment = Moment::after(Duration::from_millis(50) * tick);
                let before = drift.velocity;
                (place, turn) = hull.step(&waters, moment, place, turn, &mut drift, 0.05);
                // A mooring keeps it from being washed ashore.
                place = Position::new(place.sector, Vec3::new(x, place.local.y, 0.0));
                if tick < 100 {
                    continue;
                }
                push = push.max((drift.velocity - before).length() / 0.05);
                lean = lean.max((turn * Vec3::Y).angle_between(Vec3::Y));
                let water = waters.at(place, moment).unwrap().height;
                above = above.max((place.local.y - water).abs());
            }
            println!("{wind} m/s at {x}: {push:.1} m/s², leans {lean:.2}, {above:.2} m off");
            assert!(
                push < 25.0 && lean < 1.0 && above < 2.5,
                "{push} {lean} {above}"
            );
        }
    }

    #[test]
    fn wash_moves_uphill_then_drains_with_the_slope() {
        let (waves, bed) = beach(12.0);
        let bodies = Bodies::default();
        let waters = Waters {
            waves: &waves,
            bed: &bed,
            bodies: &bodies,
        };
        let place = at(2.0, 0.0);
        let slope = bed.coast(place, 0.0).slope;
        let mut rising = false;
        let mut draining = false;
        for i in 0..600 {
            let time = Moment::after(Duration::from_millis(100 * i));
            if let Some((water, velocity)) = waters.moving(place, time) {
                assert_eq!(water, waters.at(place, time).unwrap());
                assert!(velocity.is_finite() && velocity.length() < 4.0);
                assert!((velocity.y + slope.dot(Vec2::new(velocity.x, velocity.z))).abs() < 1e-5);
                rising |= velocity.x > 0.5;
                draining |= velocity.x < -0.5;
            }
        }
        assert!(rising && draining);
    }

    #[test]
    fn the_top_drains_while_water_farther_down_is_still_coming_in() {
        let mut front = Front {
            climbs: 0.4,
            range: 4.0,
            up: 3.0,
            down: 4.0,
            landed: 3.5,
            ..Front::default()
        };
        let edge = front.climbed();
        assert!(front.current(edge - 0.34) < 0.0);
        assert!(front.current(edge) > 0.0);
        assert_eq!(front.current(0.0), front.velocity(front.landed));
        front.landed = 5.0;
        assert!(front.current(front.climbed()) < 0.0);
        front.landed = 8.0;
        assert_eq!(front.current(front.climbed()), 0.0);
    }

    #[test]
    fn the_return_follows_the_bed_on_an_oblique_beach() {
        let (waves, _) = beach(7.0);
        let surf = waves.surf();
        let coast = Coast {
            towards: Vec2::X,
            slope: Vec2::new(-0.08, 0.06),
            depth: -0.06,
            time: -0.5,
        };
        let mut uphill = false;
        let mut downhill = false;
        for tick in 0..400 {
            let moment = Moment::after(Duration::from_millis(100 * tick));
            let (_, current, film) = surf.with_wash(&coast, at(1.0, 0.0), moment, 0.0);
            if film == 0.0 {
                assert_eq!(current, Vec2::ZERO);
            }
            uphill |= current.x > 0.3 && current.y.abs() < 1e-5;
            downhill |=
                current.x < -0.3 && current.normalize().dot(coast.slope.normalize()) > 0.999;
        }
        assert!(uphill && downhill);
    }

    #[test]
    fn the_integral_of_the_edge_speed_matches_the_run_up() {
        let (waves, bed) = beach(7.0);
        let surf = waves.surf();
        let mut coast = bed.coast(at(0.0, 0.0), 0.0);
        let mut previous = f32::INFINITY;
        for grade in [0.05, 0.1, 0.2] {
            coast.slope = -coast.towards.normalize() * grade;
            let mut front = surf.front(&coast, Vec2::ZERO, 0.0, 0.0);
            assert!(front.range < previous);
            previous = front.range;
            let mut distance = 0.0;
            for (start, duration) in [(0.0, front.up), (front.up, front.down)] {
                let step = duration / 200.0;
                for i in 0..200 {
                    front.landed = start + (i as f32 + 0.5) * step;
                    distance += front.velocity(front.landed) * step;
                    front.landed += 0.5 * step;
                    let carried = front.range * front.climbed() / front.climbs;
                    assert!((distance - carried).abs() < 1e-4);
                }
            }
            assert!(distance.abs() < 1e-4);
        }
    }

    #[test]
    fn thin_water_runs_up_the_beach_and_leaves_it() {
        let (waves, bed) = beach(12.0);
        let bodies = Bodies::default();
        let waters = Waters {
            waves: &waves,
            bed: &bed,
            bodies: &bodies,
        };
        let wet = |x: f32| {
            let moments = (0..600).map(|i| Moment::after(Duration::from_millis(100) * i));
            moments
                .filter(|&moment| waters.at(at(x, 0.0), moment).is_some())
                .count()
        };
        let [low, high, dry] = [wet(2.0), wet(8.0), wet(60.0)];
        println!("{low} {high} {dry} of 600");
        assert!(
            low > high && high > 0 && low < 600 && dry == 0,
            "{low} {high} {dry}"
        );
    }
}
