//! Movements that were made in the editor.
//!
//! A [`Clip`] says how joints, hands, feet and shapes of the face differ from another movement,
//! or from how the model stands. It is a small file of text, and becomes an ordinary movement
//! when the model is read.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::keys::{self, Key};
use crate::touch::{bring, set_turn, spot};
use crate::{Curve, Limb, Motion, Motions, MotionsError, SAMPLES, Spot};

/// The ending of files with a [`Clip`].
pub const CLIP: &str = "aclip";

/// The names of what can be held at a place, see [`Clip::handles`].
pub const HANDLES: [&str; 4] = ["left hand", "right hand", "left foot", "right foot"];

/// Longer ones would be a mistake.
const LONGEST: f32 = 600.0;

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// How something is turned and moved, from key to key.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moves {
    /// How far it is turned from where it would be, as quaternions.
    #[serde(skip_serializing_if = "is_default")]
    pub turns: Vec<Key<Quat>>,
    /// How far it is moved from where it would be, in metres, seen from the model.
    #[serde(skip_serializing_if = "is_default")]
    pub places: Vec<Key<Vec3>>,
}

impl Moves {
    /// Whether it has no key.
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty() && self.places.is_empty()
    }

    /// The turn and the place at a time.
    pub fn at(&self, time: f32, round: Option<f32>) -> (Quat, Vec3) {
        let turn = keys::at(&self.turns, time, round);
        let place = keys::at(&self.places, time, round);
        (turn.unwrap_or(Quat::IDENTITY), place.unwrap_or(Vec3::ZERO))
    }
}

/// A movement that was made in the editor, as its file has it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Clip {
    /// The model that it was made for, by its path in the project. Other people can do it too,
    /// like all movements.
    #[serde(skip_serializing_if = "is_default")]
    pub model: String,
    /// The movement of the model that it changes. Without one it changes how the model stands.
    #[serde(skip_serializing_if = "is_default")]
    pub over: String,
    /// How long it takes.
    pub seconds: f32,
    /// It goes on at its beginning after its end, so curves do so too.
    #[serde(skip_serializing_if = "is_default")]
    pub repeats: bool,
    /// By the names of joints. A turn is seen from the joint itself.
    #[serde(skip_serializing_if = "is_default")]
    pub joints: BTreeMap<String, Moves>,
    /// Hands and feet that are held at places, whatever the rest of the body does: those of
    /// [`HANDLES`]. Arms and legs bend for that. A turn is seen from the model.
    #[serde(skip_serializing_if = "is_default")]
    pub handles: BTreeMap<String, Moves>,
    /// By the names of shapes of the face, see [`Motions::shape`]. They are added to those of the
    /// movement below.
    #[serde(skip_serializing_if = "is_default")]
    pub shapes: BTreeMap<String, Vec<Key<f32>>>,
}

impl Default for Clip {
    fn default() -> Self {
        Self {
            model: String::new(),
            over: String::new(),
            seconds: 1.0,
            repeats: false,
            joints: BTreeMap::new(),
            handles: BTreeMap::new(),
            shapes: BTreeMap::new(),
        }
    }
}

/// Why a clip could not be used.
#[derive(Debug)]
pub enum ClipError {
    /// The file cannot be read.
    Read(std::io::Error),
    /// The file is not a clip.
    Text(serde_json::Error),
    /// It names something that the model does not have: what it is, and the name.
    Unknown(&'static str, String),
    /// Its length is less than 0, no number or more than ten minutes.
    Length,
    /// Its model, or the movements of it, cannot be used.
    Model(MotionsError),
}

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the clip: {e}"),
            Self::Text(e) => write!(f, "the clip has a mistake: {e}"),
            Self::Unknown(what, name) => {
                write!(
                    f,
                    "the clip names the {what} \"{name}\", which is not there"
                )
            }
            Self::Length => f.write_str("the clip takes no time, or more than ten minutes"),
            Self::Model(e) => write!(f, "the clip cannot be used for this model: {e}"),
        }
    }
}

impl std::error::Error for ClipError {}

impl Clip {
    /// Reads a `.aclip` file.
    ///
    /// # Errors
    ///
    /// If it cannot be read or is not a clip.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, ClipError> {
        Self::from_text(&std::fs::read_to_string(path).map_err(ClipError::Read)?)
    }

    /// The clip in a text.
    ///
    /// # Errors
    ///
    /// If it is not one.
    pub fn from_text(text: &str) -> Result<Self, ClipError> {
        let mut clip: Self = serde_json::from_str(text).map_err(ClipError::Text)?;
        if !(clip.seconds > 0.0 && clip.seconds <= LONGEST) {
            return Err(ClipError::Length);
        }
        // Somebody may have written it by hand.
        let all = clip.joints.values_mut().chain(clip.handles.values_mut());
        for moves in all {
            moves.turns.sort_by(|a, b| a.at.total_cmp(&b.at));
            moves.places.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        for keys in clip.shapes.values_mut() {
            keys.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        Ok(clip)
    }

    /// The text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a clip can be written")
    }

    /// How long a round is, if it repeats.
    pub fn round(&self) -> Option<f32> {
        self.repeats.then_some(self.seconds)
    }

    /// Finds everything that it names in a model.
    ///
    /// # Errors
    ///
    /// If something is not there.
    pub fn rig<'a>(&'a self, motions: &'a Motions) -> Result<Rig<'a>, ClipError> {
        let unknown = |what, name: &str| ClipError::Unknown(what, name.to_owned());
        let over = if self.over.is_empty() {
            None
        } else {
            let found = motions.find(&self.over);
            Some(found.ok_or_else(|| unknown("movement", &self.over))?)
        };
        let joints = self.joints.iter().map(|(name, moves)| {
            let joint = motions.joint(name);
            Ok((joint.ok_or_else(|| unknown("joint", name))?, moves))
        });
        let mut joints = joints.collect::<Result<Vec<_>, ClipError>>()?;
        // Parents come first.
        joints.sort_by_key(|(joint, _)| *joint);
        let handles = self.handles.iter().map(|(name, moves)| {
            let limb = handle(motions, name);
            Ok((limb.ok_or_else(|| unknown("hand or foot", name))?, moves))
        });
        let shapes = self.shapes.iter().map(|(name, keys)| {
            let shapes = motions.shape(name);
            if shapes.is_empty() {
                return Err(unknown("shape", name));
            }
            Ok((shapes, &**keys))
        });
        Ok(Rig {
            clip: self,
            motions,
            over,
            handles: handles.collect::<Result<_, ClipError>>()?,
            shapes: shapes.collect::<Result<_, ClipError>>()?,
            joints,
        })
    }
}

/// The arm or leg that a handle holds.
pub fn handle(motions: &Motions, name: &str) -> Option<Limb> {
    let build = &motions.build;
    let limbs = build.arms.iter().chain(&build.legs);
    let mut all = HANDLES.iter().zip(limbs);
    all.find(|(own, _)| **own == name)
        .and_then(|(_, limb)| *limb)
}

/// A [`Clip`] on a model.
pub struct Rig<'a> {
    clip: &'a Clip,
    motions: &'a Motions,
    over: Option<usize>,
    joints: Vec<(usize, &'a Moves)>,
    handles: Vec<(Limb, &'a Moves)>,
    shapes: Vec<(Vec<usize>, &'a [Key<f32>])>,
}

impl Rig<'_> {
    /// How much of the movement below is done at a time.
    fn part(&self, motion: usize, time: f32) -> f32 {
        let length = self.motions.all[motion].length.max(1e-3);
        let part = time / length;
        // At its end it is at the end, and not at the beginning again.
        if part > 1.0 && self.clip.repeats {
            part.fract()
        } else {
            part.min(1.0)
        }
    }

    /// The pose of the movement below, each spot seen from the joint above. `into` is emptied
    /// first.
    pub fn below(&self, time: f32, into: &mut Vec<Spot>) {
        match self.over {
            Some(over) => self.motions.sample(over, self.part(over, time), into),
            None => {
                into.clear();
                into.extend(self.motions.joints.iter().map(|j| j.rest));
            }
        }
    }

    /// The pose at a time, each spot seen from the joint above. `into` is emptied first.
    pub fn pose(&self, time: f32, into: &mut Vec<Spot>) {
        self.below(time, into);
        let round = self.clip.round();
        let ends = |pose: &[Spot]| -> Vec<Spot> {
            let all = self.handles.iter();
            all.map(|(limb, _)| spot(pose, self.motions, limb.end))
                .collect()
        };
        let ends = ends(into);
        for (joint, moves) in &self.joints {
            let (turn, place) = moves.at(time, round);
            let above = match self.motions.joints[*joint].parent {
                Some(parent) if place != Vec3::ZERO => spot(into, self.motions, parent),
                _ => Spot::IDENTITY,
            };
            let own = &mut into[*joint];
            own.rotation = (own.rotation * turn).normalize();
            own.translation += above.rotation.inverse() * place / above.scale.max(1e-6);
        }
        for ((limb, moves), end) in self.handles.iter().zip(ends) {
            let (turn, place) = moves.at(time, round);
            // Knees bend ahead, and elbows back.
            let bends = bends(self.motions, *limb);
            bring(into, self.motions, *limb, end.translation + place, bends);
            set_turn(into, self.motions, limb.end, turn * end.rotation);
        }
    }

    /// How much of each of [`Motions::shapes`] is seen at a time. `into` is emptied first.
    pub fn shapes(&self, time: f32, into: &mut Vec<f32>) {
        into.clear();
        into.resize(self.motions.shapes.len(), 0.0);
        if let Some(over) = self.over {
            for (shape, curve) in &self.motions.all[over].shapes {
                into[*shape] = curve.at(self.part(over, time));
            }
        }
        for (shapes, keys) in &self.shapes {
            let value = keys::at(keys, time, self.clip.round()).unwrap_or(0.0);
            for &shape in shapes {
                into[shape] += value;
            }
        }
    }

    /// The whole as a movement of the model.
    pub fn motion(&self, name: String) -> Motion {
        let seconds = self.clip.seconds;
        let steps = ((seconds * SAMPLES).round() as usize).max(1);
        let mut spots: Vec<Spot> = Vec::with_capacity((steps + 1) * self.motions.joints.len());
        let mut faces = vec![Vec::with_capacity(steps + 1); self.motions.shapes.len()];
        let (mut pose, mut shapes) = (Vec::new(), Vec::new());
        for step in 0..=steps {
            let time = seconds * step as f32 / steps as f32;
            self.pose(time, &mut pose);
            // Neighbours are on the same side, as everywhere.
            if let Some(from) = spots.len().checked_sub(pose.len()) {
                for (spot, before) in pose.iter_mut().zip(&spots[from..]) {
                    if spot.rotation.dot(before.rotation) < 0.0 {
                        spot.rotation = -spot.rotation;
                    }
                }
            }
            spots.extend_from_slice(&pose);
            self.shapes(time, &mut shapes);
            for (all, value) in faces.iter_mut().zip(&shapes) {
                all.push(*value);
            }
        }
        let mut motion = crate::motions::finish(name, seconds, &self.motions.joints, &spots);
        let is_seen = |values: &[f32]| values.iter().any(|v| v.abs() > 1e-4);
        // Also a shape that is brought back to 0, or the face below would show it.
        let named = |shape: usize| self.shapes.iter().any(|(all, _)| all.contains(&shape));
        let faces = faces.iter().enumerate();
        let faces = faces.filter(|(i, values)| is_seen(values) || named(*i));
        motion.shapes = faces.map(|(i, values)| (i, Curve::new(values))).collect();
        motion
    }
}

/// Which way the middle of a limb bends if it is straight, seen from the model.
fn bends(motions: &Motions, limb: Limb) -> Vec3 {
    let ahead = crate::lend::ahead(&motions.build, &motions.upright());
    let ahead = ahead.unwrap_or(Vec3::NEG_Z);
    let is_leg = motions.build.legs.contains(&Some(limb));
    if is_leg { ahead } else { -ahead }
}

impl Motions {
    /// Takes over the movements of a file of a project: those of a model, see
    /// [`borrow`](Self::borrow), or a [`Clip`], which is known by the name of its file.
    ///
    /// # Errors
    ///
    /// If it cannot be read, or does not fit to this model.
    pub fn add_file(&mut self, folder: &Path, file: &str) -> Result<(), ClipError> {
        let path = folder.join(file);
        let is_clip = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case(CLIP));
        if !is_clip {
            return self.borrow_file(&path).map_err(ClipError::Model);
        }
        let clip = Clip::read(&path)?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let own = clip.rig(self).map(|rig| rig.motion(name.to_string()));
        if let Ok(motion) = own {
            self.all.push(motion);
            return Ok(());
        }
        if clip.model.is_empty() {
            return own.map(|_| ());
        }
        // It was made for somebody with other joints.
        let mut other = Self::read(folder.join(&clip.model)).map_err(ClipError::Model)?;
        let motion = clip.rig(&other)?.motion(name.to_string());
        other.all = vec![motion];
        self.borrow(&other, "").map_err(ClipError::Model)
    }

    /// Takes over the movements of several files, those of models first, so that clips can
    /// change them. Says which ones cannot be used.
    pub fn add_files(&mut self, folder: &Path, files: &[String]) -> Vec<(String, ClipError)> {
        let mut files = files.to_vec();
        in_order(&mut files);
        let add = |file: String| self.add_file(folder, &file).err().map(|e| (file, e));
        files.into_iter().filter_map(add).collect()
    }
}

/// The order in which clips find what they change.
pub(crate) fn in_order(files: &mut [String]) {
    files.sort_by_key(|file| Path::new(file).extension().is_some_and(|e| e == CLIP));
}
