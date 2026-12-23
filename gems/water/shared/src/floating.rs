//! Things that float.

use astra_engine::prelude::*;
use astra_engine::world::Transform;

use crate::{Moment, WaterNow, Waters};

/// How heavy water is, in kilograms per cubic metre.
const WATER: f32 = 1_000.0;
const DOWN: f32 = 9.81;
/// How much water a body has to push along with it, as a part of the water in its place.
const PUSHED: f32 = 0.5;
/// The most parts that a hull can have.
pub const HULL_PARTS: usize = 64;

/// An upright part of a hull. Water pushes it up as much as is under water of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HullPart {
    /// The middle of its bottom. The surface of calm water is at a height of 0, the front is
    /// towards negative z.
    pub bottom: Vec3,
    /// How high it is, in metres.
    pub height: f32,
    /// How large it is seen from above, in square metres.
    pub area: f32,
}

/// Something that floats: a ship, a crate or a swimmer.
///
/// With [`FloatGem`], an entity with this and a [`Transform`] moves on the water. Its
/// [`Drift`] is added by itself. A crate of 1 m, with 60 cm of it under water:
///
/// ```
/// use ae_gem_water::{FloatGem, Hull, Moment, WaterGem};
/// use astra_engine::prelude::*;
///
/// let mut app = App::new();
/// app.add_gem(WaterGem).add_gem(FloatGem).init_resource::<Moment>();
/// app.world_mut().spawn((
///     Hull::block(Vec3::ONE, 0.6).unwrap(),
///     Transform::at(Vec3::new(5.0, 2.0, 0.0)),
/// ));
/// app.run_ticks(20).unwrap();
/// ```
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Transform, Drift)]
pub struct Hull {
    parts: Vec<HullPart>,
    size: Vec3,
    mass: f32,
    /// Where it is balanced, from the origin of the entity.
    pub balance: Vec3,
    /// How hard it is to turn around x, y and z, in kg m².
    pub inertia: Vec3,
    /// How strongly water holds it, along its own x, y and z: the coefficients in the usual
    /// formula for drag. Low along z lets a ship glide.
    pub drag: Vec3,
    /// How fast it loses speed against the water even when slow: the part per second.
    pub damping: f32,
    /// Whether it only turns around the upright axis, as a swimmer does.
    pub stays_upright: bool,
}

/// How a floating thing moves. Rules can change it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq)]
pub struct Drift {
    /// Metres per second.
    pub velocity: Vec3,
    /// How it turns: the axis, as long as the radians per second.
    pub spin: Vec3,
    /// What pushes it besides the water, such as an engine or sails, in newtons. It stays
    /// until it is changed.
    pub push: Vec3,
    /// What turns it besides the water, such as a rudder, in newton metres.
    pub turn: Vec3,
}

/// What water does to a hull, and gravity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Forces {
    /// In newtons, at [`Hull::balance`]. With gravity.
    pub force: Vec3,
    /// In newton metres.
    pub torque: Vec3,
    /// How much of the hull is under water, from 0 to 1.
    pub wet: f32,
    /// The mass with the water that moves along, in kilograms. A physics engine should use it
    /// instead of the mass, or very light things shake.
    pub mass: f32,
}

impl Hull {
    /// A block that lies `draught` metres deep in calm water, and weighs as much as the water
    /// that it takes the place of. Its origin is at the height of the calm surface. The size
    /// is the width, the height and the length. Good for crates, boats and ships.
    ///
    /// Returns None if a number is not one, or if it would hardly float: the draught must be
    /// more than 0 and at most 99% of the height.
    pub fn block(size: Vec3, draught: f32) -> Option<Self> {
        let is_right = |v: f32, most: f32| v > 0.0 && v <= most;
        if !(size.to_array().iter().all(|v| is_right(*v, 2_000.0))
            && is_right(draught, size.y * 0.99))
        {
            return None;
        }
        // Long ones feel more waves along their length.
        let [wide, long] = {
            let ratio = size.z / size.x;
            let many = |ratio: f32, size: f32| match () {
                () if size < 3.0 || ratio < 1.5 => 2,
                () if size < 60.0 => 4,
                () => 6,
            };
            [many(1.0 / ratio, size.x), many(ratio, size.z)]
        };
        let count = wide * long;
        // Parts have no width. Moved out by this much, they hold the block upright as well as
        // the whole of it would.
        let place = |i: usize, count: usize, size: f32| {
            let n = count as f32;
            let middle = (i as f32 + 0.5) / n - 0.5;
            middle * size / (1.0 - 1.0 / (n * n)).sqrt()
        };
        let parts = (0..count).map(|i| HullPart {
            bottom: Vec3::new(
                place(i % wide, wide, size.x),
                -draught,
                place(i / wide, long, size.z),
            ),
            height: size.y,
            area: size.x * size.z / count as f32,
        });
        let mass = WATER * size.x * size.z * draught;
        Self::from_parts(parts.collect(), mass).map(|hull| Self {
            size,
            inertia: inertia_of(size, mass),
            ..hull
        })
    }

    /// A swimmer of this height, with 90% of the body under water. The origin is at the
    /// surface.
    pub fn swimmer(height: f32) -> Option<Self> {
        let size = Vec3::new(height * 0.28, height, height * 0.18);
        let mut hull = Self::block(size, height * 0.9)?;
        hull.stays_upright = true;
        hull.damping = 1.5;
        Some(hull)
    }

    /// A hull of any shape with this mass in kilograms. The parts together should have the
    /// volume of the whole hull. It floats wherever its mass and their volume are even.
    ///
    /// Returns None if a number is not one or cannot be, or without parts or with more than
    /// [`HULL_PARTS`].
    pub fn from_parts(parts: Vec<HullPart>, mass: f32) -> Option<Self> {
        let is_right = |v: f32| v > 0.0 && v <= 1e12;
        let are_right = parts.iter().all(|part| {
            let near = part.bottom.abs().max_element();
            near <= 2_000.0 && is_right(part.height) && is_right(part.area)
        });
        if parts.is_empty() || parts.len() > HULL_PARTS || !are_right || !is_right(mass) {
            return None;
        }
        let area: f32 = parts.iter().map(|part| part.area).sum();
        let mut low = Vec3::INFINITY;
        let mut high = Vec3::NEG_INFINITY;
        let mut balance = Vec3::ZERO;
        for part in &parts {
            // About the width of the part, which has none of its own.
            let half = part.area.sqrt() / 2.0;
            low = low.min(part.bottom - Vec3::new(half, 0.0, half));
            high = high.max(part.bottom + Vec3::new(half, part.height, half));
            balance += part.bottom * part.area / area;
        }
        let size = high - low;
        // In the middle of the water that it takes the place of, so that it does not tip over.
        balance.y = low.y + 0.5 * (mass / (WATER * area)).min(size.y);
        Some(Self {
            parts,
            size,
            mass,
            balance,
            inertia: inertia_of(size, mass),
            drag: Vec3::new(1.0, 1.0, 0.1),
            damping: 0.4,
            stays_upright: false,
        })
    }

    /// Its mass in kilograms.
    pub fn mass(&self) -> f32 {
        self.mass
    }

    /// Its parts.
    pub fn parts(&self) -> &[HullPart] {
        &self.parts
    }

    /// Its width, height and length around all parts, in metres.
    pub fn size(&self) -> Vec3 {
        self.size
    }

    /// What the water at this moment does to a hull at a place, for a physics engine. `drift`
    /// is how it moves; what else pushes it is not added.
    ///
    /// With few steps per second, forces alone can make light things shake.
    /// [`step`](Self::step) does not have that problem.
    pub fn forces(
        &self,
        waters: &Waters,
        moment: Moment,
        place: Position,
        rotation: Quat,
        drift: &Drift,
    ) -> Forces {
        let wets = self.wet_parts(waters, moment, place, rotation);
        let touch = self.touch(&wets, rotation, drift.velocity, drift.spin, 0.0);
        Forces {
            force: touch.force,
            torque: touch.torque,
            wet: touch.wet,
            mass: self.mass + touch.pushed,
        }
    }

    /// Where the parts are, and the water there. Parts over land are left out.
    fn wet_parts(
        &self,
        waters: &Waters,
        moment: Moment,
        place: Position,
        rotation: Quat,
    ) -> [Option<WetPart>; HULL_PARTS] {
        let up = rotation * Vec3::Y;
        let lies = (1.0 - up.y * up.y).max(0.0).sqrt();
        let mut wets = [None; HULL_PARTS];
        for (wet, part) in wets.iter_mut().zip(&self.parts) {
            let middle = part.bottom + Vec3::Y * part.height / 2.0;
            let way = rotation * middle;
            let high = part.height * up.y.abs() + part.area.sqrt() * lies;
            *wet = waters.moving(place + way, moment).map(|(water, moves)| {
                let over = place.local.y + way.y - water.height;
                // Deep down, waves move the water less.
                let below = (-over - high / 2.0).max(0.0);
                let waves = (moves - water.flow) / (1.0 + 0.05 * below);
                WetPart {
                    part: *part,
                    arm: rotation * (middle - self.balance),
                    over,
                    high,
                    moves: water.flow + waves,
                }
            });
        }
        wets
    }

    /// The forces after a step of time in which the hull moves like this.
    fn touch(
        &self,
        wets: &[Option<WetPart>],
        rotation: Quat,
        velocity: Vec3,
        spin: Vec3,
        time: f32,
    ) -> Touch {
        let mut touch = Touch::new(Vec3::NEG_Y * self.mass * DOWN);
        let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis);
        let up = axes[1];
        let volume: f32 = self.parts.iter().map(|part| part.area * part.height).sum();
        // How much of it is under water at rest.
        let rest = (self.mass / (WATER * volume)).min(1.0);
        // The sides that water meets, shared among the parts by their volume.
        let sides = Vec3::new(
            self.size.y * self.size.z,
            self.size.x * self.size.z,
            self.size.x * self.size.y,
        );
        for part in wets.iter().flatten() {
            let WetPart {
                arm, high, moves, ..
            } = *part;
            let room = part.part.area * part.part.height;
            let share = room / volume;
            let speed = velocity + spin.cross(arm) - moves;
            let over = part.over + speed.y * time;
            let wet = (0.5 - over / high).clamp(0.0, 1.0);
            if wet == 0.0 {
                continue;
            }
            // Water pushes at the middle of what is under it.
            let arm = arm - up * (up.y.signum() * (1.0 - wet) * part.part.height / 2.0);
            let lift = WATER * DOWN * room;
            touch.wet += wet * share;
            touch.pushed += PUSHED * WATER * room * wet;
            touch.carried += moves * PUSHED * WATER * room * wet;
            touch.push(arm, Vec3::Y * lift * wet);
            if wet < 1.0 {
                // The push gets weaker as the part goes up.
                touch.hold(arm, Vec3::Y, lift / high * time);
            }
            for (axis, way) in axes.into_iter().enumerate() {
                let along = speed.dot(way);
                let drag = 0.5 * WATER * self.drag[axis] * sides[axis] * share * along.abs();
                // Forward, slow damping is weak too.
                let slow = self.damping * self.drag[axis].min(1.0);
                let damping = slow * self.mass * share * (wet / rest).min(1.0);
                let strong = drag * wet + damping;
                touch.push(arm, way * -strong * along);
                touch.hold(arm, way, strong);
            }
        }
        touch
    }

    /// Moves a hull by a step of time: with the water, gravity, and what else pushes it.
    ///
    /// The step looks for the speed that fits to the forces at its end (the implicit Euler
    /// method), so even long steps never add energy, for light and for heavy things.
    pub fn step(
        &self,
        waters: &Waters,
        moment: Moment,
        place: Position,
        rotation: Quat,
        drift: &mut Drift,
        time: f32,
    ) -> (Position, Quat) {
        let wets = self.wet_parts(waters, moment, place, rotation);
        let (velocity, spin) = (finite(drift.velocity), finite(drift.spin));
        let before = self.touch(&wets, rotation, velocity, spin, 0.0);
        let (mut new, mut new_spin) = (velocity, spin);
        // Newton's method. Almost always the second round only confirms the first.
        for _ in 0..6 {
            let touch = self.touch(&wets, rotation, new, new_spin, time);
            let mass = self.mass + touch.pushed;
            // Water that begins to move along brings its own speed, so the hull gets slower as
            // it dives in.
            let kept = ((self.mass + before.pushed) / mass).min(1.0);
            let water = touch.carried / touch.pushed.max(1e-9);
            let from = velocity * kept + water * (1.0 - kept);
            let from_spin = spin * kept;
            let push = (touch.force + drift.push) * time - (new - from) * mass;
            // The water makes it harder to turn too.
            let inertia = turned(rotation, self.inertia * (mass / self.mass));
            let late = Vec3::from(inertia.map(|row| Vec3::from(row).dot(new_spin - from_spin)));
            let turn = (touch.torque + drift.turn) * time - late;
            let mut rows = [[0.0_f64; 7]; 6];
            for (row, held) in rows.iter_mut().zip(touch.held) {
                for (value, held) in row.iter_mut().zip(held) {
                    *value = f64::from(held) * f64::from(time);
                }
            }
            for i in 0..3 {
                rows[i][i] += f64::from(mass);
                rows[i][6] = f64::from(push[i]);
                for k in 0..3 {
                    rows[3 + i][3 + k] += f64::from(inertia[i][k]);
                }
                rows[3 + i][6] = f64::from(turn[i]);
            }
            let [vx, vy, vz, wx, wy, wz] = solve(rows).map(|v| v as f32);
            let (more, more_spin) = (Vec3::new(vx, vy, vz), Vec3::new(wx, wy, wz));
            new += more;
            new_spin += more_spin;
            if self.stays_upright {
                new_spin = Vec3::Y * new_spin.y;
            }
            let fast = more.length() + more_spin.length() * self.size.max_element();
            if fast < 1e-3 {
                break;
            }
        }
        // Whatever rules put in, nothing gets faster than this.
        drift.velocity = finite(new).clamp_length_max(200.0);
        drift.spin = finite(new_spin).clamp_length_max(20.0);
        let mut new_rotation = Quat::from_scaled_axis(drift.spin * time) * rotation;
        if self.stays_upright {
            new_rotation = Quat::from_rotation_arc(new_rotation * Vec3::Y, Vec3::Y) * new_rotation;
        }
        let new_rotation = new_rotation.normalize();
        // It turns around where it is balanced, and not around its origin.
        let moved = rotation * self.balance - new_rotation * self.balance;
        (place + drift.velocity * time + moved, new_rotation)
    }
}

/// A part of a hull, and the water where it is.
#[derive(Clone, Copy)]
struct WetPart {
    part: HullPart,
    /// From where the hull is balanced to the middle of the part.
    arm: Vec3,
    /// How far its middle is over the water.
    over: f32,
    /// How high it is as it is turned now.
    high: f32,
    /// How fast the water moves.
    moves: Vec3,
}

/// The inertia of a block with this size.
fn inertia_of(size: Vec3, mass: f32) -> Vec3 {
    let square = size * size;
    let sums = [
        square.y + square.z,
        square.x + square.z,
        square.x + square.y,
    ];
    Vec3::from(sums) * mass / 12.0
}

fn finite(v: Vec3) -> Vec3 {
    if v.is_finite() { v } else { Vec3::ZERO }
}

/// The inertia of something turned, as rows along the axes of the world.
fn turned(rotation: Quat, inertia: Vec3) -> [[f32; 3]; 3] {
    let axes = [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| rotation * axis);
    let mut rows = [[0.0; 3]; 3];
    for (i, row) in rows.iter_mut().enumerate() {
        for (k, value) in row.iter_mut().enumerate() {
            *value = (0..3).map(|n| axes[n][i] * inertia[n] * axes[n][k]).sum();
        }
    }
    rows
}

/// All that touches a hull, added up.
struct Touch {
    force: Vec3,
    torque: Vec3,
    wet: f32,
    pushed: f32,
    /// The momentum of the water that moves along.
    carried: Vec3,
    /// How forces shrink with the change of speed: along x, y, z, then around them.
    held: [[f32; 6]; 6],
}

impl Touch {
    fn new(force: Vec3) -> Self {
        Self {
            force,
            torque: Vec3::ZERO,
            wet: 0.0,
            pushed: 0.0,
            carried: Vec3::ZERO,
            held: [[0.0; 6]; 6],
        }
    }

    fn push(&mut self, arm: Vec3, force: Vec3) {
        self.force += force;
        self.torque += arm.cross(force);
    }

    /// Says that a force along one direction shrinks by this much for each metre per second.
    fn hold(&mut self, arm: Vec3, way: Vec3, strong: f32) {
        let around = arm.cross(way);
        let ways = [way.x, way.y, way.z, around.x, around.y, around.z];
        for (row, a) in self.held.iter_mut().zip(ways) {
            for (value, b) in row.iter_mut().zip(ways) {
                *value += strong * a * b;
            }
        }
    }
}

/// Solves six equations; the last column is the right side. Their matrix is symmetric and all
/// of its masses are positive, so no rows have to be swapped.
fn solve(mut rows: [[f64; 7]; 6]) -> [f64; 6] {
    for i in 0..6 {
        for below in i + 1..6 {
            let part = rows[below][i] / rows[i][i];
            let row = rows[i];
            for (value, above) in rows[below].iter_mut().zip(row) {
                *value -= part * above;
            }
        }
    }
    let mut found = [0.0; 6];
    for i in (0..6).rev() {
        let rest: f64 = (i + 1..6).map(|k| rows[i][k] * found[k]).sum();
        found[i] = (rows[i][6] - rest) / rows[i][i];
    }
    found
}

/// How a ship lies on the water, from [`Waters::ride`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ride {
    /// The height of the water under it, in metres above 0. Its origin goes there if that is
    /// at its waterline.
    pub height: f32,
    /// How far the bow is up, in radians.
    pub pitch: f32,
    /// How far it leans to the right, in radians.
    pub roll: f32,
    /// All of it as a rotation, with the heading.
    pub rotation: Quat,
}

impl Waters<'_> {
    /// How a ship of this length and width lies on the water, worked out from nothing but the
    /// water. `heading` is the turn around the upright axis in radians; at 0 it faces negative
    /// z.
    ///
    /// For ships that others steer: a server sends only where they are and their heading, and
    /// each client puts them on the water that it draws. There is no state, so nothing can
    /// drift apart. None if there is no water.
    pub fn ride(
        &self,
        place: Position,
        heading: f32,
        length: f32,
        width: f32,
        moment: Moment,
    ) -> Option<Ride> {
        const ALONG: i8 = 5;
        const ACROSS: i8 = 3;
        let turned = Quat::from_rotation_y(heading);
        let (forward, right) = (turned * Vec3::NEG_Z, turned * Vec3::X);
        // The plane that fits best to the water under the ship.
        let (mut count, mut sum) = (0.0, 0.0);
        let (mut rise, mut lean) = ([0.0_f32; 2], [0.0_f32; 2]);
        let mut first = None;
        for i in 0..ALONG * ACROSS {
            let part = |n: i8, count: i8| (f32::from(n) + 0.5) / f32::from(count) - 0.5;
            let along = part(i % ALONG, ALONG) * length.max(0.1);
            let across = part(i / ALONG, ACROSS) * width.max(0.1);
            let Some(water) = self.at(place + forward * along + right * across, moment) else {
                continue;
            };
            let from = *first.get_or_insert(water.level);
            let height = water.height - from;
            count += 1.0;
            sum += height;
            rise = [rise[0] + along * height, rise[1] + along * along];
            lean = [lean[0] + across * height, lean[1] + across * across];
        }
        let is_whole = count == f32::from(ALONG * ACROSS);
        let slope = |[a, b]: [f32; 2]| if is_whole { a / b } else { 0.0 };
        let (pitch, roll) = (slope(rise).atan(), -slope(lean).atan());
        Some(Ride {
            height: first? + sum / count,
            pitch,
            roll,
            rotation: turned * Quat::from_rotation_x(pitch) * Quat::from_rotation_z(-roll),
        })
    }
}

/// Moves everything that has a [`Hull`] with the water, in every tick. Add it next to
/// [`WaterGem`](crate::WaterGem) if the project needs it, and keep the resource [`Moment`] at
/// the time of the shared clock.
pub struct FloatGem;

/// When hulls move, in `FixedUpdate`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HullsMove;

impl Gem for FloatGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<crate::WaterGem>();
    }

    fn build(&self, app: &mut App) {
        WorldGem.build(app);
        app.init_resource::<Moment>().add_systems(
            FixedUpdate,
            float.in_set(HullsMove).after(crate::WavesFollow),
        );
    }
}

fn float(
    now: WaterNow,
    time: Res<TickTime>,
    mut hulls: Query<(&Hull, &Sector, &mut Transform, &mut Drift)>,
) {
    let time = time.delta.as_secs_f32();
    let (waters, moment) = (now.waters(), now.moment());
    hulls
        .par_iter_mut()
        .for_each(|(hull, sector, mut transform, mut drift)| {
            let place = Position {
                sector: *sector,
                local: transform.translation,
            };
            let mut moved = *drift;
            let step = hull.step(&waters, moment, place, transform.rotation, &mut moved, time);
            // What lies still in calm water does not count as changed.
            let is_still = moved.velocity.length() < 1e-4 && moved.spin.length() < 1e-4;
            if is_still && drift.velocity.length() < 1e-4 && drift.spin.length() < 1e-4 {
                return;
            }
            *drift = moved;
            // Relative to the old sector. The world gem moves it on after the tick.
            transform.translation += step.0 - place;
            transform.rotation = step.1;
        });
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{Bed, Bodies, River, RiverPoint, Sea, WaterGem, Waves};

    struct World {
        waves: Waves,
        bed: Bed,
        bodies: Bodies,
    }

    impl World {
        fn new(wind: f32) -> Self {
            let sea = Sea {
                wind: [wind, 0.0],
                ..Sea::default()
            };
            Self {
                waves: Waves::of(&sea),
                bed: Bed::default(),
                bodies: Bodies::default(),
            }
        }

        fn waters(&self) -> Waters<'_> {
            Waters {
                waves: &self.waves,
                bed: &self.bed,
                bodies: &self.bodies,
            }
        }
    }

    const TICK: f32 = 0.05;

    /// A thing and how it moves.
    struct Body {
        hull: Hull,
        place: Position,
        rotation: Quat,
        drift: Drift,
    }

    impl Body {
        fn new(hull: Hull, y: f32) -> Self {
            Self {
                hull,
                place: Position::new(Sector::new(2, -1), Vec3::new(40.0, y, 7.0)),
                rotation: Quat::IDENTITY,
                drift: Drift::default(),
            }
        }

        fn tick(&mut self, world: &World, tick: u32) {
            let moment = Moment::after(Duration::from_millis(50) * tick);
            let (place, rotation) = self.hull.step(
                &world.waters(),
                moment,
                self.place,
                self.rotation,
                &mut self.drift,
                TICK,
            );
            (self.place, self.rotation) = (place, rotation);
        }

        /// How far it leans, in radians.
        fn lean(&self) -> f32 {
            (self.rotation * Vec3::Y).angle_between(Vec3::Y)
        }
    }

    /// From a matchbox to an oil tanker, light and heavy.
    fn hulls() -> Vec<Hull> {
        [
            ([0.05, 0.02, 0.08], 0.001),
            ([0.05, 0.02, 0.08], 0.019),
            ([1.0, 1.0, 1.0], 0.02),
            ([1.0, 1.0, 1.0], 0.6),
            ([1.0, 1.0, 1.0], 0.95),
            ([2.0, 1.2, 5.0], 0.4),
            ([12.0, 14.0, 60.0], 5.0),
            ([60.0, 40.0, 400.0], 24.0),
            ([1_000.0, 100.0, 1_000.0], 50.0),
        ]
        .map(|(size, draught)| Hull::block(Vec3::from(size), draught).unwrap())
        .into()
    }

    #[test]
    fn things_come_to_rest_at_their_draught() {
        let world = World::new(0.0);
        let mut hulls = hulls();
        hulls.push(Hull::swimmer(1.8).unwrap());
        for hull in hulls {
            for start in [0.5, -0.5] {
                let high = hull.size().y;
                let mut body = Body::new(hull.clone(), high * start);
                body.rotation = Quat::from_rotation_z(0.2) * Quat::from_rotation_x(0.1);
                for tick in 0..6_000 {
                    body.tick(&world, tick);
                }
                let y = body.place.local.y;
                assert!(y.abs() < high * 0.002, "{} at {y}", hull.size());
                assert!(body.lean() < 0.002, "{} leans {}", hull.size(), body.lean());
                assert!(body.drift.velocity.length() < 1e-3);
                // Archimedes: the water in its place weighs as much as the body.
                let moment = Moment::default();
                let touch = hull.forces(
                    &world.waters(),
                    moment,
                    body.place,
                    body.rotation,
                    &body.drift,
                );
                let volume = hull.size().x * hull.size().y * hull.size().z;
                let part = hull.mass() / (1_000.0 * volume);
                assert!((touch.wet - part).abs() < 0.005, "{} {part}", touch.wet);
                assert!(touch.force.length() < hull.mass() * 0.05);
            }
        }
    }

    #[test]
    fn calm_water_never_gives_energy() {
        let world = World::new(0.0);
        for hull in hulls() {
            // Dropped from high up, so that it dives in fast.
            let mut body = Body::new(hull.clone(), hull.size().y * 0.5 + 3.0);
            body.rotation = Quat::from_rotation_z(0.3);
            // The highest that it gets within ten seconds only gets lower.
            let mut before = f32::INFINITY;
            for part in 0..6 {
                let mut most = 0.0_f32;
                for tick in 0..200 {
                    body.tick(&world, tick);
                    most = most.max(body.place.local.y.abs());
                }
                assert!(most <= before + 1e-4, "{} in {part}: {most}", hull.size());
                before = most;
            }
        }
    }

    /// What is light has little to push water away with, however fast it falls.
    #[test]
    fn light_things_do_not_dive() {
        let world = World::new(0.0);
        let hull = Hull::block(Vec3::ONE, 0.1).unwrap();
        let mut body = Body::new(hull, 5.0);
        let mut lowest = 0.0_f32;
        for tick in 0..100 {
            body.tick(&world, tick);
            lowest = lowest.min(body.place.local.y);
        }
        assert!(lowest > -0.85, "{lowest}");
    }

    #[test]
    fn storms_do_not_throw_things_around() {
        let world = World::new(22.0);
        for hull in hulls() {
            let mut body = Body::new(hull.clone(), 0.0);
            let is_ship = hull.size().z > 50.0;
            for tick in 0..12_000 {
                body.tick(&world, tick);
                assert!(body.place.local.is_finite() && body.rotation.is_finite());
                if tick < 200 {
                    continue;
                }
                let moment = Moment::after(Duration::from_millis(50) * (tick + 1));
                let water = world.waters().at(body.place, moment).unwrap();
                let off = (body.place.local.y - water.height).abs();
                // Large ones lie on many waves at once. What hardly floats is pulled under by
                // crests, and takes a while to come up.
                let part = hull.mass() / (1_000.0 * hull.size().element_product());
                let most = match () {
                    () if is_ship => 8.0,
                    () if part > 0.9 => 10.0,
                    () => 1.0,
                };
                assert!(off < most, "{} {part} is {off} m off", hull.size());
                let speed = body.drift.velocity.length();
                assert!(speed < 12.0, "{} has {speed} m/s", hull.size());
                assert!(!is_ship || body.lean() < 0.6, "{}", body.lean());
            }
        }
    }

    #[test]
    fn a_boat_drifts_down_a_river() {
        let mut world = World::new(5.0);
        world.bed = Bed::dry();
        let points = [0.0, 100.0, 200.0, 300.0].map(|x: f32| RiverPoint {
            place: Vec3::new(x, 60.0 - x * 0.005, (x / 60.0).sin() * 15.0),
            width: 20.0,
            depth: 2.0,
            speed: 1.5,
        });
        let river = River::new(Sector::new(2, -1), &points).unwrap();
        let name = astra_engine::ecs::world::World::new().spawn_empty().id();
        world.bodies.insert(name, river);
        let mut boat = Body::new(Hull::block(Vec3::new(1.6, 0.8, 4.0), 0.3).unwrap(), 60.0);
        boat.place = Position::new(Sector::new(2, -1), Vec3::new(10.0, 60.0, 2.5));
        for tick in 0..1_600 {
            boat.tick(&world, tick);
        }
        // 80 s with about 1.6 m/s.
        let at = boat.place.local;
        assert!((90.0..150.0).contains(&at.x), "{at}");
        let water = world.waters().at(boat.place, Moment::default()).unwrap();
        assert!((at.y - water.height).abs() < 0.05, "{at} {water:?}");
    }

    #[test]
    fn it_does_not_matter_where_in_the_world() {
        let world = World::new(12.0);
        let run = |sector| {
            let mut body = Body::new(Hull::block(Vec3::new(3.0, 2.0, 9.0), 0.8).unwrap(), 0.0);
            body.place = Position::new(sector, Vec3::new(511.0, 0.0, 3.0));
            let start = body.place;
            for tick in 0..400 {
                body.tick(&world, tick);
            }
            (body.place - start, body.rotation)
        };
        let far = 64 * 15_000;
        assert_eq!(run(Sector::ORIGIN), run(Sector::new(far, -far)));
    }

    #[test]
    fn ships_ride_the_slope_under_them() {
        let world = World::new(15.0);
        let place = Position::new(Sector::ORIGIN, Vec3::new(3.0, 0.0, 9.0));
        let moment = Moment::after(Duration::from_secs(9));
        for heading in [0.0, 1.0, 2.5, -2.0] {
            // So small that the water under it is a plane.
            let ride = world.waters().ride(place, heading, 0.4, 0.2, moment);
            let ride = ride.unwrap();
            let water = world.waters().at(place, moment).unwrap();
            assert!((ride.height - water.height).abs() < 0.01);
            let up = ride.rotation * Vec3::Y;
            assert!((up - water.normal).length() < 0.02, "{up} {}", water.normal);
        }
        // A long ship does not follow every wave.
        let turned = |length| {
            let pitch = |i: u32| {
                let moment = Moment::after(Duration::from_millis(500) * i);
                let ride = world
                    .waters()
                    .ride(place, 0.5, length, length / 7.0, moment);
                ride.unwrap().pitch.abs()
            };
            (0..100).map(pitch).sum::<f32>()
        };
        assert!(turned(200.0) < turned(10.0) * 0.4);
    }

    #[test]
    fn hulls_that_cannot_be_are_refused() {
        let block = |x: f32, y: f32, z: f32, draught| Hull::block(Vec3::new(x, y, z), draught);
        assert!(block(1.0, 1.0, 1.0, 1.0).is_none());
        assert!(block(1.0, 1.0, 1.0, 0.0).is_none());
        assert!(block(1.0, f32::NAN, 1.0, 0.5).is_none());
        assert!(block(1.0, 1.0, f32::INFINITY, 0.5).is_none());
        assert!(Hull::from_parts(Vec::new(), 1.0).is_none());
        let part = HullPart {
            bottom: Vec3::ZERO,
            height: 1.0,
            area: 1.0,
        };
        assert!(Hull::from_parts(vec![part; HULL_PARTS + 1], 1.0).is_none());
        assert!(Hull::from_parts(vec![part], f32::NAN).is_none());
    }

    #[test]
    fn the_gem_moves_hulls_and_lets_them_rest() {
        let mut app = App::new();
        app.add_gem(WaterGem).add_gem(FloatGem);
        app.run_ticks(1).unwrap();
        app.world_mut().resource_mut::<Sea>().wind = [0.0; 2];
        let hull = Hull::block(Vec3::ONE, 0.5).unwrap();
        // It leaves its sector.
        let place = Transform::at(Vec3::new(511.0, 1.0, 0.0));
        let entity = app.world_mut().spawn((hull, place)).id();
        app.world_mut().get_mut::<Drift>(entity).unwrap().velocity = Vec3::X * 9.0;
        app.run_ticks(4_000).unwrap();
        let get = |app: &App| *app.world().get::<Transform>(entity).unwrap();
        assert_eq!(app.world().get::<Sector>(entity).unwrap().x, 1);
        assert!(get(&app).translation.y.abs() < 0.001);
        let before = get(&app);
        app.run_ticks(100).unwrap();
        assert_eq!(before, get(&app));
    }
}
