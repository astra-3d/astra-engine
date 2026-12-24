//! Movements from glTF files.

use std::fmt;
use std::ops::Range;
use std::path::Path;

use astra_engine::math::Vec4;
use astra_engine::prelude::*;
use gltf::animation::Interpolation;
use gltf::animation::util::ReadOutputs;

use crate::Build;

/// How often a movement is sampled when it is read, in a second.
pub const SAMPLES: f32 = 30.0;
/// More would be a mistake in the file, and would need all memory.
const LONGEST: f32 = 600.0;

/// A place, a turn and a size, seen from the joint above.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// How it is turned.
    pub rotation: Quat,
    /// Where it is, in metres.
    pub translation: Vec3,
    /// How large it is, the same in all directions.
    pub scale: f32,
}

impl Spot {
    /// At the middle of the joint above.
    pub const IDENTITY: Self = Self {
        rotation: Quat::IDENTITY,
        translation: Vec3::ZERO,
        scale: 1.0,
    };

    /// Part of the way to another one, from 0 to 1.
    #[must_use]
    pub fn mix(self, to: Self, part: f32) -> Self {
        Self {
            // The short way round.
            rotation: self.rotation.lerp(to.rotation, part),
            translation: self.translation.lerp(to.translation, part),
            scale: self.scale + (to.scale - self.scale) * part,
        }
    }

    /// What is at `inner` in here, seen from outside.
    #[must_use]
    pub fn around(self, inner: Self) -> Self {
        Self {
            rotation: self.rotation * inner.rotation,
            translation: self.translation + self.rotation * (inner.translation * self.scale),
            scale: self.scale * inner.scale,
        }
    }
}

/// A joint of a skeleton.
#[derive(Clone, Debug, PartialEq)]
pub struct Joint {
    /// Its name in the file.
    pub name: String,
    /// The number of its node in the file.
    pub node: usize,
    /// The joint above. It comes earlier in the list.
    pub parent: Option<usize>,
    /// Where it is without a movement.
    pub rest: Spot,
}

/// A movement, such as a walk.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    /// Its name in the file.
    pub name: String,
    /// How long it takes, in seconds.
    pub length: f32,
    /// The spots of all joints for each sample, at even distances from the beginning to the end,
    /// and both of these are among them.
    pub spots: Vec<Spot>,
    /// How fast the ground goes by under the feet, in metres per second. 0 for one that stays
    /// where it is.
    pub ground_speed: f32,
    /// The joint that carries the whole body away, if one does: that of a roll goes ahead with
    /// it, and that of a walk on the spot does not.
    pub root: Option<usize>,
}

impl Motion {
    /// How many samples there are, without the one at the end. At least 1.
    pub fn steps(&self, joints: usize) -> usize {
        self.spots.len() / joints.max(1) - 1
    }
}

/// The skeleton and the movements in a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motions {
    /// Parents come before their children.
    pub joints: Vec<Joint>,
    /// In the order of the file.
    pub all: Vec<Motion>,
    /// Which joint is which part of the body.
    pub build: Build,
}

/// Why movements could not be read.
#[derive(Debug)]
pub enum MotionsError {
    /// The file cannot be read or breaks the rules of glTF.
    Read(gltf::Error),
    /// The file is damaged.
    Damaged(&'static str),
}

impl fmt::Display for MotionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the movements: {e}"),
            Self::Damaged(what) => write!(f, "the movements are damaged: {what}"),
        }
    }
}

impl std::error::Error for MotionsError {}

type Track<T> = Option<(Vec<f32>, Vec<T>, Interpolation)>;

/// The changes of one node in a file.
#[derive(Default)]
struct Tracks {
    turns: Track<Quat>,
    ways: Track<Vec3>,
    sizes: Track<Vec3>,
}

/// The value at a time. `mix` goes from one to another, and `curve` adds four parts up.
fn at<T: Copy>(
    track: &Track<T>,
    time: f32,
    mix: fn(T, T, f32) -> T,
    curve: fn([T; 4], [f32; 4]) -> T,
) -> Option<T> {
    let (times, values, kind) = track.as_ref()?;
    let next = times.partition_point(|&t| t <= time);
    // A curve has a value between two slopes for each time.
    let value = |i: usize| match kind {
        Interpolation::CubicSpline => values[i * 3 + 1],
        _ => values[i],
    };
    if next == 0 || next == times.len() {
        return Some(value(next.saturating_sub(1)));
    }
    let i = next - 1;
    let gap = times[next] - times[i];
    let t = (time - times[i]) / gap;
    Some(match kind {
        Interpolation::Step => value(i),
        Interpolation::Linear => mix(value(i), value(next), t),
        Interpolation::CubicSpline => {
            let (t2, t3) = (t * t, t * t * t);
            let parts = [value(i), values[i * 3 + 2], value(next), values[next * 3]];
            let much = [
                2.0 * t3 - 3.0 * t2 + 1.0,
                (t3 - 2.0 * t2 + t) * gap,
                3.0 * t2 - 2.0 * t3,
                (t3 - t2) * gap,
            ];
            curve(parts, much)
        }
    })
}

fn turn(a: Quat, b: Quat, t: f32) -> Quat {
    a.slerp(b, t)
}

fn turn_curve(parts: [Quat; 4], much: [f32; 4]) -> Quat {
    let sum = std::iter::zip(parts, much).fold(Vec4::ZERO, |sum, (q, m)| sum + Vec4::from(q) * m);
    Quat::from_vec4(sum).normalize()
}

fn way_curve(parts: [Vec3; 4], much: [f32; 4]) -> Vec3 {
    std::iter::zip(parts, much).fold(Vec3::ZERO, |sum, (v, m)| sum + v * m)
}

/// Checks the times and the number of values, so that nothing has to be checked later.
fn track<T>(
    times: Option<Vec<f32>>,
    values: Vec<T>,
    kind: Interpolation,
) -> Result<Track<T>, MotionsError> {
    let times = times.ok_or(MotionsError::Damaged("a movement has no times"))?;
    let each = if kind == Interpolation::CubicSpline {
        3
    } else {
        1
    };
    let is_sound = !times.is_empty()
        && times.len() * each == values.len()
        && times.iter().all(|t| t.is_finite())
        && times.is_sorted();
    if !is_sound {
        return Err(MotionsError::Damaged(
            "times and values do not fit together",
        ));
    }
    Ok(Some((times, values, kind)))
}

fn spot(transform: &gltf::scene::Transform) -> Spot {
    let (translation, rotation, scale) = transform.clone().decomposed();
    let rotation = Quat::from_array(rotation);
    Spot {
        rotation: if rotation.length() > 1e-6 && rotation.is_finite() {
            rotation.normalize()
        } else {
            Quat::IDENTITY
        },
        translation: translation.into(),
        scale: scale.iter().sum::<f32>() / 3.0,
    }
}

impl Motions {
    /// Reads the skeleton and the movements of a `.gltf` or `.glb` file.
    ///
    /// A joint that grows by another amount in each direction grows by their middle in all.
    ///
    /// # Errors
    ///
    /// If the file cannot be read or is damaged.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, MotionsError> {
        let path = path.as_ref();
        let file = gltf::Gltf::open(path).map_err(MotionsError::Read)?;
        let buffers = gltf::import_buffers(&file.document, path.parent(), file.blob)
            .map_err(MotionsError::Read)?;
        let document = file.document;
        let count = document.nodes().len();
        let mut parents = vec![None; count];
        for node in document.nodes() {
            for child in node.children() {
                parents[child.index()] = Some(node.index());
            }
        }
        let mut places = vec![usize::MAX; count];
        let mut joints: Vec<Joint> = Vec::with_capacity(count);
        let mut open: Vec<_> = document
            .nodes()
            .filter(|n| parents[n.index()].is_none())
            .collect();
        while let Some(node) = open.pop() {
            if places[node.index()] != usize::MAX {
                return Err(MotionsError::Damaged("its nodes form a circle"));
            }
            places[node.index()] = joints.len();
            joints.push(Joint {
                name: node.name().unwrap_or_default().to_owned(),
                node: node.index(),
                parent: parents[node.index()].map(|p| places[p]),
                rest: spot(&node.transform()),
            });
            open.extend(node.children());
        }
        if joints.iter().any(|j| {
            let Spot {
                translation, scale, ..
            } = j.rest;
            !translation.is_finite() || !scale.is_finite()
        }) {
            return Err(MotionsError::Damaged("a node is not at a finite place"));
        }
        let mut all = Vec::new();
        for (i, animation) in document.animations().enumerate() {
            let mut tracks: Vec<Tracks> = Vec::new();
            tracks.resize_with(joints.len(), Tracks::default);
            for channel in animation.channels() {
                let place = places[channel.target().node().index()];
                let Some(here) = tracks.get_mut(place) else {
                    continue;
                };
                let reader = channel.reader(|b| Some(&buffers.get(b.index())?.0));
                let times = reader.read_inputs().map(Iterator::collect);
                let kind = channel.sampler().interpolation();
                match reader.read_outputs() {
                    Some(ReadOutputs::Rotations(all)) => {
                        let all = all.into_f32().map(Quat::from_array).collect();
                        here.turns = track(times, all, kind)?;
                    }
                    Some(ReadOutputs::Translations(all)) => {
                        here.ways = track(times, all.map(Vec3::from).collect(), kind)?;
                    }
                    Some(ReadOutputs::Scales(all)) => {
                        here.sizes = track(times, all.map(Vec3::from).collect(), kind)?;
                    }
                    // Shapes that blend.
                    Some(ReadOutputs::MorphTargetWeights(_)) => {}
                    None => return Err(MotionsError::Damaged("a movement has no values")),
                }
            }
            let name = animation.name().map(str::to_owned);
            let name = name.unwrap_or_else(|| format!("Animation {}", i + 1));
            all.push(sample(name, &joints, &tracks)?);
        }
        let mut motions = Self {
            joints,
            all,
            build: Build::default(),
        };
        motions.build = Build::of(&motions);
        Ok(motions)
    }

    /// The number of a movement. Large and small letters do not matter, and neither does what
    /// some programs write in front, as in `Armature|Walk`.
    pub fn find(&self, name: &str) -> Option<usize> {
        let same = |m: &Motion| m.name.eq_ignore_ascii_case(name);
        let parts = |m: &Motion| {
            let mut parts = m.name.rsplit('|');
            parts.any(|part| part.trim().eq_ignore_ascii_case(name))
        };
        let repeats = |m: &Motion| {
            let last = m.name.rsplit('|').next().unwrap_or_default().trim();
            let cut = last.len().saturating_sub("_loop".len());
            let end = last.get(cut..).unwrap_or_default();
            end.eq_ignore_ascii_case("_loop") && last[..cut].eq_ignore_ascii_case(name)
        };
        let all = || self.all.iter();
        let exact = all().position(same);
        let exact = exact.or_else(|| all().position(parts));
        exact.or_else(|| all().position(repeats))
    }

    /// The number of a joint, by its name in the file. Or by what it is, which is the same for
    /// every [person](Build): `hips`, `upper body`, `chest`, `neck`, `head`, and with `left` or
    /// `right` in front `shoulder`, `arm`, `forearm`, `hand`, `leg`, `shin`, `foot` and `toes`.
    pub fn joint(&self, name: &str) -> Option<usize> {
        let exact = self.joints.iter().position(|j| j.name == name);
        exact.or_else(|| self.build.joint(name))
    }

    /// The spot of one joint at a part of a movement, from 0 to 1, seen from the joint above.
    pub fn spot(&self, motion: usize, joint: usize, part: f32) -> Spot {
        let Some(own) = self.joints.get(joint) else {
            return Spot::IDENTITY;
        };
        let Some(motion) = self.all.get(motion) else {
            return own.rest;
        };
        let count = self.joints.len();
        let steps = motion.steps(count);
        let at = part.clamp(0.0, 1.0) * steps as f32;
        let step = (at as usize).min(steps - 1);
        let spot = |step: usize| motion.spots[step * count + joint];
        spot(step).mix(spot(step + 1), at - step as f32)
    }

    /// A joint and all that hang on it. They follow each other in the list.
    pub fn below(&self, name: &str) -> Option<Range<usize>> {
        self.joint(name).map(|joint| self.under(joint))
    }

    /// The spots of all joints at a part of a movement, from 0 to 1, each seen from the joint
    /// above. `into` is emptied first.
    pub fn sample(&self, motion: usize, part: f32, into: &mut Vec<Spot>) {
        into.clear();
        let count = self.joints.len();
        let Some(motion) = self.all.get(motion).filter(|_| count > 0) else {
            into.extend(self.joints.iter().map(|j| j.rest));
            return;
        };
        let steps = motion.steps(count);
        let at = part.clamp(0.0, 1.0) * steps as f32;
        let first = (at as usize).min(steps - 1);
        let from = &motion.spots[first * count..][..count];
        let to = &motion.spots[(first + 1) * count..][..count];
        let part = at - first as f32;
        into.extend(from.iter().zip(to).map(|(a, b)| a.mix(*b, part)));
    }

    /// Changes spots that are seen from the joint above into ones seen from the model.
    pub fn stand(&self, spots: &mut [Spot]) {
        for i in 0..spots.len().min(self.joints.len()) {
            if let Some(parent) = self.joints[i].parent {
                spots[i] = spots[parent].around(spots[i]);
            }
        }
    }
}

fn sample(name: String, joints: &[Joint], tracks: &[Tracks]) -> Result<Motion, MotionsError> {
    let ends = tracks.iter().flat_map(|t| {
        let turns = t.turns.as_ref().and_then(|t| t.0.last());
        let ways = t.ways.as_ref().and_then(|t| t.0.last());
        let sizes = t.sizes.as_ref().and_then(|t| t.0.last());
        [turns, ways, sizes].into_iter().flatten().copied()
    });
    let length = ends.fold(0.0, f32::max);
    if length > LONGEST {
        return Err(MotionsError::Damaged(
            "a movement takes more than ten minutes",
        ));
    }
    let steps = ((length * SAMPLES).round() as usize).max(1);
    let mut spots: Vec<Spot> = Vec::with_capacity((steps + 1) * joints.len());
    for step in 0..=steps {
        let time = length * step as f32 / steps as f32;
        for (i, (joint, tracks)) in joints.iter().zip(tracks).enumerate() {
            let turned = at(&tracks.turns, time, turn, turn_curve);
            let moved = at(&tracks.ways, time, Vec3::lerp, way_curve);
            let grown = at(&tracks.sizes, time, Vec3::lerp, way_curve);
            let mut spot = Spot {
                rotation: turned.map_or(joint.rest.rotation, Quat::normalize),
                translation: moved.unwrap_or(joint.rest.translation),
                scale: grown.map_or(joint.rest.scale, |s| s.element_sum() / 3.0),
            };
            let Spot {
                rotation,
                translation,
                scale,
            } = spot;
            if !(rotation.is_finite() && translation.is_finite() && scale.is_finite()) {
                return Err(MotionsError::Damaged("a value is not a finite number"));
            }
            // Neighbours are on the same side, so that nobody has to look for the short way.
            if step > 0 && spots[(step - 1) * joints.len() + i].rotation.dot(rotation) < 0.0 {
                spot.rotation = -rotation;
            }
            spots.push(spot);
        }
    }
    let mut motion = Motion {
        name,
        length,
        spots,
        ground_speed: 0.0,
        root: None,
    };
    motion.ground_speed = ground_speed(&motion, joints);
    motion.root = root(&motion, joints);
    Ok(motion)
}

/// The highest joint that is somewhere else at the end.
fn root(motion: &Motion, joints: &[Joint]) -> Option<usize> {
    let last = motion.steps(joints.len()) * joints.len();
    (0..joints.len()).find(|&i| {
        let way = motion.spots[last + i].translation - motion.spots[i].translation;
        // Hands and feet can end somewhere else too, but nothing below them is the body.
        let below = joints.iter().skip(i + 1);
        let below = below.take_while(|j| j.parent >= Some(i));
        way.length() > 0.2 && below.count() * 2 > joints.len()
    })
}

/// The lowest joint stands on the ground, so the ground goes by as fast as it moves.
fn ground_speed(motion: &Motion, joints: &[Joint]) -> f32 {
    let steps = motion.steps(joints.len());
    if motion.length <= 0.0 || steps < 4 {
        return 0.0;
    }
    let standing = |step: usize| {
        let mut all = motion.spots[step * joints.len()..][..joints.len()].to_vec();
        for i in 0..all.len() {
            if let Some(parent) = joints[i].parent {
                all[i] = all[parent].around(all[i]);
            }
        }
        all
    };
    // Nodes that nothing moves, such as the one around all others, lie on the ground too.
    let first = standing(0);
    let mut moves = vec![false; joints.len()];
    let all: Vec<Vec<Spot>> = (0..=steps).map(standing).collect();
    for spots in &all {
        for (i, spot) in spots.iter().enumerate() {
            moves[i] |= spot.translation.distance(first[i].translation) > 1e-3;
        }
    }
    // While somebody who runs is in the air, no foot tells anything.
    let heights = || {
        let all = all.iter().flat_map(|spots| spots.iter().zip(&moves));
        all.filter(|(_, moves)| **moves)
            .map(|(spot, _)| spot.translation.y)
    };
    let (low, high) = (
        heights().fold(f32::INFINITY, f32::min),
        heights().fold(f32::NEG_INFINITY, f32::max),
    );
    let ground = low + (high - low) * 0.015;
    let each = motion.length / steps as f32;
    let mut speeds: Vec<f32> = all
        .windows(2)
        .filter_map(|pair| {
            let low = |i: &usize| pair[0][*i].translation.y + pair[1][*i].translation.y;
            let foot = (0..joints.len())
                .filter(|&i| moves[i])
                .min_by(|a, b| low(a).total_cmp(&low(b)))?;
            if low(&foot) * 0.5 > ground {
                return None;
            }
            let way = pair[1][foot].translation - pair[0][foot].translation;
            Some(way.with_y(0.0).length() / each)
        })
        .collect();
    speeds.sort_unstable_by(f32::total_cmp);
    let middle = speeds.get(speeds.len() / 2).copied().unwrap_or(0.0);
    // Somebody who breathes does not walk.
    if middle < 0.15 { 0.0 } else { middle }
}
