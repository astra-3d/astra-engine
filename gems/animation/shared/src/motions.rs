//! Movements from glTF files.

use std::fmt;
use std::ops::Range;
use std::path::Path;

use astra_engine::math::{Mat4, Vec4};
use astra_engine::prelude::*;
use gltf::animation::Interpolation;
use gltf::animation::util::ReadOutputs;

use crate::flesh::{Flesh, flesh};
use crate::mirror::Mirror;
use crate::motion::{Motion, size, stand};
use crate::{Build, Curve};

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

/// The skeleton and the movements in a file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motions {
    /// Parents come before their children.
    pub joints: Vec<Joint>,
    /// In the order of the file.
    pub all: Vec<Motion>,
    /// Which joint is which part of the body.
    pub build: Build,
    /// The names of the shapes that blend, such as a smile, of all its meshes.
    pub shapes: Vec<String>,
    /// How the model was drawn, seen from the model, if its nodes stand in another way.
    pub(crate) drawn: Vec<Spot>,
    pub(crate) size: f32,
    pub(crate) mirror: Mirror,
    /// What hangs on each joint. Empty if there is no file.
    pub(crate) flesh: Vec<Flesh>,
}

/// Why movements could not be read.
#[derive(Debug)]
pub enum MotionsError {
    /// The file cannot be read or breaks the rules of glTF.
    Read(gltf::Error),
    /// The file is damaged.
    Damaged(&'static str),
    /// The movements are for a body that is built in another way.
    Unlike,
}

impl fmt::Display for MotionsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the movements: {e}"),
            Self::Damaged(what) => write!(f, "the movements are damaged: {what}"),
            Self::Unlike => f.write_str(
                "the movements are for another kind of body. Both have to be people, or have \
                 joints with the same names",
            ),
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

/// How much of some shapes is seen: their numbers, the times, and the values for each time.
type Weights = (Vec<usize>, Track<f32>);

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
        let mut shapes = Vec::new();
        let mut all = Vec::new();
        for (i, animation) in document.animations().enumerate() {
            let mut tracks: Vec<Tracks> = Vec::new();
            tracks.resize_with(joints.len(), Tracks::default);
            let mut weights: Vec<Weights> = Vec::new();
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
                    Some(ReadOutputs::MorphTargetWeights(all)) => {
                        let mesh = channel.target().node().mesh();
                        let own = mesh.map_or_else(Vec::new, |m| numbers(&m, &mut shapes));
                        let times =
                            times.ok_or(MotionsError::Damaged("a movement has no times"))?;
                        let all = all.into_f32().collect();
                        weights.push((own, Some((times, all, kind))));
                    }
                    None => return Err(MotionsError::Damaged("a movement has no values")),
                }
            }
            let name = animation.name().map(str::to_owned);
            let name = name.unwrap_or_else(|| format!("Animation {}", i + 1));
            let mut motion = sample(name, &joints, &tracks, &weights)?;
            motion.shapes = curves(&weights, motion.length)?;
            all.push(motion);
        }
        // Also those that no movement needs.
        for mesh in document.nodes().filter_map(|n| n.mesh()) {
            numbers(&mesh, &mut shapes);
        }
        let mut motions = Self {
            joints,
            all,
            build: Build::default(),
            shapes,
            drawn: Vec::new(),
            size: 0.0,
            mirror: Mirror::default(),
            flesh: Vec::new(),
        };
        motions.flesh = flesh(&document, &buffers, &motions.joints, &places);
        motions.size = size(&motions.joints);
        motions.build = Build::of(&motions);
        motions.drawn = drawn(&document, &buffers, &motions.joints, &places);
        motions.mirror = Mirror::new(&motions.joints, &motions.upright());
        Ok(motions)
    }

    /// The longest side of a box around the skeleton, in metres.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// How all joints stand before anything moves, seen from the model.
    pub(crate) fn upright(&self) -> Vec<Spot> {
        if self.drawn.len() == self.joints.len() {
            return self.drawn.clone();
        }
        let mut rest: Vec<Spot> = self.joints.iter().map(|j| j.rest).collect();
        self.stand(&mut rest);
        rest
    }

    /// The number of a movement. Large and small letters do not matter, and neither does what
    /// some programs write in front, as in `Armature|Walk`. One that was
    /// [borrowed](Self::borrow) is also found with its file, as in `mannequin:Walk`.
    pub fn find(&self, name: &str) -> Option<usize> {
        if let Some((from, name)) = name.split_once(':') {
            let is_from = |m: &&Motion| !m.from.is_empty() && m.from.eq_ignore_ascii_case(from);
            let found = self.find_in(name, |m| is_from(&m));
            if found.is_some() {
                return found;
            }
        }
        // The own ones come first.
        let own = self.find_in(name, |m| m.from.is_empty());
        own.or_else(|| self.find_in(name, |m| !m.from.is_empty()))
    }

    fn find_in(&self, name: &str, fits: impl Fn(&Motion) -> bool) -> Option<usize> {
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
        let exact = all().position(|m| fits(m) && same(m));
        let exact = exact.or_else(|| all().position(|m| fits(m) && parts(m)));
        exact.or_else(|| all().position(|m| fits(m) && repeats(m)))
    }

    /// The number of a joint, by its name in the file. Or by what it is, which is the same for
    /// every [person](Build): `hips`, `upper body`, `chest`, `neck`, `head`, and with `left` or
    /// `right` in front `shoulder`, `arm`, `forearm`, `hand`, `leg`, `shin`, `foot` and `toes`.
    pub fn joint(&self, name: &str) -> Option<usize> {
        let exact = self.joints.iter().position(|j| j.name == name);
        exact.or_else(|| self.build.joint(name))
    }

    /// The numbers of the shapes with a name. Large and small letters, `_` and whether it ends with
    /// `Left` or `L` do not matter. A name without a side finds both: `mouthSmile` those of
    /// `mouthSmile_L` and `mouthSmileRight`.
    pub fn shape(&self, name: &str) -> Vec<usize> {
        // Mostly it is written like in the file, and this is asked very often.
        if let Some(exact) = self.shapes.iter().position(|s| s == name) {
            return vec![exact];
        }
        let sides = |is_side: &dyn Fn(&str) -> bool| -> Vec<usize> {
            let all = self.shapes.iter().enumerate();
            all.filter(|(_, s)| is_side(s)).map(|(i, _)| i).collect()
        };
        let ends = ["_L", "_R", "Left", "Right"];
        let both = sides(&|s| s.strip_prefix(name).is_some_and(|end| ends.contains(&end)));
        if both.len() == 2 {
            return both;
        }
        let mut all = self.shapes.iter();
        if let Some(like) = all.position(|s| plain(s).eq(plain(name))) {
            return vec![like];
        }
        if plain(name).next().is_none() {
            return Vec::new();
        }
        let is_side = |shape: &str| {
            let mut letters = plain(shape);
            plain(name).all(|c| letters.next() == Some(c))
                && matches!(letters.next(), Some('l' | 'r'))
                && letters.next().is_none()
        };
        sides(&is_side)
    }

    /// The spot of one joint at a part of a movement, from 0 to 1, seen from the joint above.
    pub fn spot(&self, motion: usize, joint: usize, part: f32) -> Spot {
        let Some(own) = self.joints.get(joint) else {
            return Spot::IDENTITY;
        };
        let Some(motion) = self.all.get(motion) else {
            return own.rest;
        };
        motion.spot(joint, part).unwrap_or(own.rest)
    }

    /// A joint and all that hang on it. They follow each other in the list.
    ///
    /// `face` is no joint and has none below it, but movements for it still move shapes.
    pub fn below(&self, name: &str) -> Option<Range<usize>> {
        let joints = self.joint(name).map(|joint| self.under(joint));
        let is_face = name.eq_ignore_ascii_case("face") && !self.shapes.is_empty();
        joints.or(is_face.then_some(0..0))
    }

    /// The spots of all joints at a part of a movement, from 0 to 1, each seen from the joint
    /// above. `into` is emptied first.
    pub fn sample(&self, motion: usize, part: f32, into: &mut Vec<Spot>) {
        into.clear();
        let Some(motion) = self.all.get(motion) else {
            into.extend(self.joints.iter().map(|j| j.rest));
            return;
        };
        motion.each(part, 0..self.joints.len(), |_, spot| into.push(spot));
    }

    /// Changes spots that are seen from the joint above into ones seen from the model.
    pub fn stand(&self, spots: &mut [Spot]) {
        stand(&self.joints, spots);
    }
}

/// How the skin was put on the skeleton. In some files the nodes stand in the middle of a
/// movement, and then arms that were drawn stretched out hang down there. Empty if the nodes
/// stand as drawn.
fn drawn(
    document: &gltf::Document,
    buffers: &[gltf::buffer::Data],
    joints: &[Joint],
    places: &[usize],
) -> Vec<Spot> {
    let mut rest: Vec<Spot> = joints.iter().map(|j| j.rest).collect();
    stand(joints, &mut rest);
    let mut found: Vec<Option<Spot>> = vec![None; joints.len()];
    for skin in document.skins() {
        let reader = skin.reader(|b| Some(&buffers.get(b.index())?.0));
        let Some(binds) = reader.read_inverse_bind_matrices() else {
            continue;
        };
        for (joint, bind) in skin.joints().zip(binds) {
            let matrix = Mat4::from_cols_array_2d(&bind).inverse();
            let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
            let place = places[joint.index()];
            if matrix.is_finite() && rotation.is_finite() && place < found.len() {
                found[place] = Some(Spot {
                    rotation: rotation.normalize(),
                    translation,
                    scale: scale.element_sum() / 3.0,
                });
            }
        }
    }
    let Some((top, first)) = found.iter().enumerate().find_map(|(i, s)| Some((i, (*s)?))) else {
        return Vec::new();
    };
    // The skin may be somewhere else than the model. The highest joint says where.
    let scale = rest[top].scale / first.scale.max(1e-6);
    let rotation = rest[top].rotation * first.rotation.inverse();
    let whole = Spot {
        rotation,
        translation: rest[top].translation - rotation * (first.translation * scale),
        scale,
    };
    let mut all: Vec<Spot> = Vec::with_capacity(joints.len());
    for (joint, found) in joints.iter().zip(&found) {
        let above = joint.parent.map_or(Spot::IDENTITY, |p| all[p]);
        all.push(found.map_or_else(|| above.around(joint.rest), |s| whole.around(s)));
    }
    let is_same =
        std::iter::zip(&all, &rest).all(|(a, b)| a.rotation.dot(b.rotation).abs() > 0.9999);
    if is_same { Vec::new() } else { all }
}

/// The name of a shape without what programs write in different ways.
fn plain(name: &str) -> impl Iterator<Item = char> {
    let name = name.trim_end_matches('_');
    let side = [("left", 'l'), ("right", 'r')].into_iter();
    let mut side = side.filter_map(|(long, short)| {
        let from = name.len().checked_sub(long.len()).filter(|f| *f > 0)?;
        let is_side = name.get(from..)?.eq_ignore_ascii_case(long);
        is_side.then_some((&name[..from], Some(short)))
    });
    let (name, side) = side.next().unwrap_or((name, None));
    let letters = name.chars().filter(|c| c.is_alphanumeric());
    letters.flat_map(char::to_lowercase).chain(side)
}

/// The numbers of the shapes of a mesh. Meshes with a shape of the same name share it. The names
/// are those that the renderer gives them.
fn numbers(mesh: &gltf::Mesh<'_>, all: &mut Vec<String>) -> Vec<usize> {
    let count = mesh.primitives().map(|p| p.morph_targets().len()).max();
    let extras = mesh.extras().as_ref();
    let extras = extras.and_then(|e| serde_json::from_str::<serde_json::Value>(e.get()).ok());
    let names = extras
        .as_ref()
        .and_then(|e| e.get("targetNames")?.as_array());
    let name = |i: usize| names.and_then(|names| names.get(i)?.as_str().map(str::to_owned));
    let number = |i: usize| {
        let name = name(i).unwrap_or_else(|| format!("Shape {}", i + 1));
        all.iter().position(|n| *n == name).unwrap_or_else(|| {
            all.push(name);
            all.len() - 1
        })
    };
    (0..count.unwrap_or(0)).map(number).collect()
}

fn curves(weights: &[Weights], length: f32) -> Result<Vec<(usize, Curve)>, MotionsError> {
    let mut curves: Vec<(usize, Curve)> = Vec::new();
    for (shapes, all) in weights {
        let (count, Some((times, values, kind))) = (shapes.len(), all) else {
            continue;
        };
        let each = if *kind == Interpolation::CubicSpline {
            3
        } else {
            1
        };
        for (i, &shape) in shapes.iter().enumerate() {
            // For each time come all shapes, and for a curve first all slopes before it.
            let own = (0..times.len() * each).map(|row| values.get(row * count + i).copied());
            let own = own.collect::<Option<Vec<f32>>>();
            let own = own.ok_or(MotionsError::Damaged("a face has too few values"))?;
            let own = track(Some(times.clone()), own, *kind)?;
            let steps = ((length * SAMPLES).ceil() as usize).max(1);
            let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
            let curve = |parts: [f32; 4], much: [f32; 4]| {
                std::iter::zip(parts, much).map(|(p, m)| p * m).sum()
            };
            let all = (0..=steps).map(|step| {
                let time = length * step as f32 / steps as f32;
                at(&own, time, mix, curve).unwrap_or(0.0)
            });
            let curve = Curve::new(&all.collect::<Vec<f32>>());
            curves.retain(|(other, _)| *other != shape);
            curves.push((shape, curve));
        }
    }
    curves.sort_by_key(|(shape, _)| *shape);
    Ok(curves)
}

fn sample(
    name: String,
    joints: &[Joint],
    tracks: &[Tracks],
    weights: &[Weights],
) -> Result<Motion, MotionsError> {
    let ends = tracks.iter().flat_map(|t| {
        let turns = t.turns.as_ref().and_then(|t| t.0.last());
        let ways = t.ways.as_ref().and_then(|t| t.0.last());
        let sizes = t.sizes.as_ref().and_then(|t| t.0.last());
        [turns, ways, sizes].into_iter().flatten().copied()
    });
    let faces = weights
        .iter()
        .filter_map(|(_, track)| track.as_ref()?.0.last().copied());
    let length = ends.chain(faces).fold(0.0, f32::max);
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
    Ok(finish(name, length, joints, &spots))
}

/// Packs a movement, and finds out how it goes over the ground.
pub(crate) fn finish(name: String, length: f32, joints: &[Joint], spots: &[Spot]) -> Motion {
    let mut motion = Motion::pack(name, length, joints, spots);
    motion.ground_speed = ground_speed(length, spots, joints);
    motion.root = root(spots, joints);
    if let Some((root, turns)) = turns(spots, joints, motion.root) {
        (motion.root, motion.turns) = (Some(root), Curve::new(&turns));
    }
    motion
}

/// A body that has turned by less than this at the end only sways, in radians.
const TURNED: f32 = 0.35;

/// How far the body has turned to its left at each sample, if it looks somewhere else at the end:
/// of the joint that carries it away, or of the highest one that turns.
fn turns(spots: &[Spot], joints: &[Joint], root: Option<usize>) -> Option<(usize, Vec<f32>)> {
    let count = joints.len();
    let last = spots.len() / count - 1;
    let carries = |joint: usize| {
        let below = joints.iter().skip(joint + 1);
        below.take_while(|j| j.parent >= Some(joint)).count() * 2 > count
    };
    let of = |joint: usize| {
        let turn = |step: usize| {
            let mut whole = spots[step * count + joint].rotation;
            let mut next = joints[joint].parent;
            while let Some(parent) = next {
                whole = spots[step * count + parent].rotation * whole;
                next = joints[parent].parent;
            }
            whole
        };
        let back = turn(0).inverse();
        let mut before = 0.0;
        let mut turns = Vec::with_capacity(last + 1);
        for step in 0..=last {
            let turn = turn(step) * back;
            // Nobody knows where somebody looks who stands on the head.
            if (turn * Vec3::Y).y < 0.4 {
                return None;
            }
            let ahead = turn * Vec3::NEG_Z;
            let (pi, now) = (std::f32::consts::PI, f32::atan2(-ahead.x, -ahead.z));
            before += (now - before + pi).rem_euclid(2.0 * pi) - pi;
            turns.push(before);
        }
        (before.abs() > TURNED).then_some(turns)
    };
    let mut all = root.into_iter().chain((0..count).filter(|j| carries(*j)));
    let (joint, turns) = all.find_map(|joint| Some((joint, of(joint)?)))?;
    // The hips swing with each step, and that belongs to the pose.
    let reach = ((SAMPLES * 0.3) as usize).min(last / 4);
    let even = (0..=last).map(|i| {
        let near = reach.min(i).min(last - i);
        let all = &turns[i - near..=i + near];
        all.iter().sum::<f32>() / all.len() as f32
    });
    Some((joint, even.collect()))
}

/// The highest joint that is somewhere else at the end.
fn root(spots: &[Spot], joints: &[Joint]) -> Option<usize> {
    let last = spots.len() - joints.len();
    (0..joints.len()).find(|&i| {
        let way = spots[last + i].translation - spots[i].translation;
        // Hands and feet can end somewhere else too, but nothing below them is the body.
        let below = joints.iter().skip(i + 1);
        let below = below.take_while(|j| j.parent >= Some(i));
        way.length() > 0.2 && below.count() * 2 > joints.len()
    })
}

/// The lowest joint stands on the ground, so the ground goes by as fast as it moves.
fn ground_speed(length: f32, spots: &[Spot], joints: &[Joint]) -> f32 {
    let steps = (spots.len() / joints.len().max(1)).max(1) - 1;
    if length <= 0.0 || steps < 4 {
        return 0.0;
    }
    let standing = |step: usize| {
        let mut all = spots[step * joints.len()..][..joints.len()].to_vec();
        stand(joints, &mut all);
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
    let each = length / steps as f32;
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
