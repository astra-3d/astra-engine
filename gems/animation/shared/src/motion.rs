//! One movement, packed small.
//!
//! What stands still is written once. What moves is written with 16 bits for each number, and
//! only as often in a second as it takes to stay close to what was in the file.

use std::ops::Range;

use astra_engine::math::Vec4;
use astra_engine::prelude::*;

use crate::face::Curve;
use crate::{Joint, Spot};

/// How far a joint may be from where the file has it, as a part of the size of the skeleton. For
/// a person it is half a millimetre.
const NEAR: f32 = 0.0003;
/// A change that is smaller than this is none: of a turn, and of a place as a part of the size.
const STILL: f32 = 3e-5;
/// Samples are left out by these steps, as long as the movement stays the same.
const SPARSER: [f32; 6] = [8.0, 5.0, 3.0, 2.0, 1.5, 1.0];
/// No sample, for a joint that does not turn or move.
const NONE: u32 = u32::MAX;

/// How one joint moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Track {
    /// What stays the same. Of a place and a size that change, it is the middle.
    pub still: Spot,
    /// How far the place goes to each side of the middle.
    pub wide: Vec3,
    /// How far the size goes to each side of the middle.
    pub grows: f32,
    /// Where its turns are in a sample, or `u32::MAX` if it does not turn.
    pub turn: u32,
    /// Where its places are in a sample, or `u32::MAX` if it does not move.
    pub place: u32,
}

/// A movement, such as a walk.
#[derive(Clone, Debug, PartialEq)]
pub struct Motion {
    /// Its name in the file.
    pub name: String,
    /// The file it was lent from, without folder and ending. Empty for the model's own.
    pub from: String,
    /// How long it takes, in seconds.
    pub length: f32,
    /// How fast the ground goes by under the feet, in metres per second. 0 for one that stays
    /// where it is.
    pub ground_speed: f32,
    /// The joint that carries the whole body away, if one does: that of a roll goes ahead with
    /// it, and that of a walk on the spot does not.
    pub root: Option<usize>,
    /// How far the body has turned to its left when so much of the movement is done, in radians.
    /// Always 0 if it looks to the same side at the end.
    pub turns: Curve,
    /// How much of some of [`Motions::shapes`](crate::Motions::shapes) is seen, by their number.
    pub shapes: Vec<(usize, Curve)>,
    steps: usize,
    tracks: Vec<Track>,
    /// All samples, one after the other.
    samples: Vec<[i16; 4]>,
    stride: usize,
}

fn pack(value: Vec4) -> [i16; 4] {
    let most = f32::from(i16::MAX);
    (value * most)
        .round()
        .to_array()
        .map(|v| v.clamp(-most, most) as i16)
}

#[inline]
fn unpack([x, y, z, w]: [i16; 4]) -> Vec4 {
    Vec4::new(x.into(), y.into(), z.into(), w.into()) * (1.0 / f32::from(i16::MAX))
}

fn place(spot: &Spot) -> Vec4 {
    spot.translation.extend(spot.scale)
}

/// The size of a skeleton: the longest side of the box around it.
pub(crate) fn size(joints: &[Joint]) -> f32 {
    let mut rest: Vec<Spot> = joints.iter().map(|j| j.rest).collect();
    stand(joints, &mut rest);
    let first = rest.first().map_or(Vec3::ZERO, |s| s.translation);
    let (low, high) = rest.iter().fold((first, first), |(low, high), s| {
        (low.min(s.translation), high.max(s.translation))
    });
    (high - low).max_element().max(1e-3)
}

/// Changes spots that are seen from the joint above into ones seen from the model.
pub(crate) fn stand(joints: &[Joint], spots: &mut [Spot]) {
    for i in 0..spots.len().min(joints.len()) {
        if let Some(parent) = joints[i].parent {
            spots[i] = spots[parent].around(spots[i]);
        }
    }
}

impl Motion {
    /// Packs the spots of all joints for each sample, at even distances from the beginning to the
    /// end. Neighbours have to be on the same side, see [`Quat`].
    pub(crate) fn pack(name: String, length: f32, joints: &[Joint], spots: &[Spot]) -> Self {
        let count = joints.len().max(1);
        let whole = (spots.len() / count).saturating_sub(1).max(1);
        let size = size(joints);
        let moves: Vec<[bool; 2]> = (0..joints.len())
            .map(|joint| {
                let all = || spots[joint..].iter().step_by(count);
                let first = spots[joint];
                let turns = all().any(|s| {
                    let gap = Vec4::from(s.rotation) - Vec4::from(first.rotation);
                    gap.abs().max_element() > STILL
                });
                // The place of the parent may be in other units than metres.
                let near = STILL * size.max(first.translation.length());
                let goes = all().any(|s| {
                    s.translation.distance(first.translation) > near
                        || (s.scale - first.scale).abs() > STILL * first.scale.abs()
                });
                [turns, goes]
            })
            .collect();
        let mut packed = Self {
            name,
            from: String::new(),
            length,
            ground_speed: 0.0,
            root: None,
            turns: Curve::default(),
            shapes: Vec::new(),
            steps: whole,
            tracks: Vec::new(),
            samples: Vec::new(),
            stride: 0,
        };
        for sparser in SPARSER {
            let steps = ((whole as f32 / sparser).ceil() as usize).clamp(1, whole);
            packed.write(steps, whole, &moves, spots);
            if steps == whole || packed.is_near(joints, spots, whole, size * NEAR) {
                break;
            }
        }
        packed
    }

    fn write(&mut self, steps: usize, whole: usize, moves: &[[bool; 2]], spots: &[Spot]) {
        let count = moves.len();
        let sample = |joint: usize, step: usize| {
            let at = step as f32 * whole as f32 / steps as f32;
            let first = (at as usize).min(whole - 1);
            let from = spots[first * count + joint];
            from.mix(spots[(first + 1) * count + joint], at - first as f32)
        };
        self.steps = steps;
        self.tracks.clear();
        let mut next = 0;
        let mut take = |is_needed: bool| {
            let own = next;
            next += u32::from(is_needed);
            if is_needed { own } else { NONE }
        };
        for (joint, &[turns, goes]) in moves.iter().enumerate() {
            let mut still = sample(joint, 0);
            let mut half = Vec4::ZERO;
            if goes {
                let all = || (0..=steps).map(|step| place(&sample(joint, step)));
                let low = all().fold(Vec4::INFINITY, Vec4::min);
                let high = all().fold(Vec4::NEG_INFINITY, Vec4::max);
                let middle = (low + high) * 0.5;
                half = (high - low) * 0.5;
                (still.translation, still.scale) = (middle.truncate(), middle.w);
            }
            self.tracks.push(Track {
                still,
                wide: half.truncate(),
                grows: half.w,
                turn: take(turns),
                place: take(goes),
            });
        }
        self.stride = next as usize;
        self.samples.clear();
        self.samples.resize(self.stride * (steps + 1), [0; 4]);
        for step in 0..=steps {
            let own = &mut self.samples[step * self.stride..][..self.stride];
            for (joint, track) in self.tracks.iter().enumerate() {
                if track.turn == NONE && track.place == NONE {
                    continue;
                }
                let spot = sample(joint, step);
                if track.turn != NONE {
                    own[track.turn as usize] = pack(spot.rotation.into());
                }
                if track.place != NONE {
                    let half = track.wide.extend(track.grows);
                    let gap = place(&spot) - place(&track.still);
                    // A side that does not change has no width.
                    let part = gap / half.max(Vec4::splat(1e-12));
                    own[track.place as usize] = pack(part);
                }
            }
        }
        // `mix` leaves turns on the same side only for one pair, so go over them all.
        for step in 1..=steps {
            let (before, own) = self.samples.split_at_mut(step * self.stride);
            let before = &before[(step - 1) * self.stride..];
            for track in self.tracks.iter().filter(|t| t.turn != NONE) {
                let at = track.turn as usize;
                if unpack(before[at]).dot(unpack(own[at])) < 0.0 {
                    own[at] = own[at].map(|v| -v);
                }
            }
        }
    }

    /// Whether all joints are where they were in each of the samples.
    fn is_near(&self, joints: &[Joint], spots: &[Spot], whole: usize, near: f32) -> bool {
        let count = joints.len();
        // What hangs on a joint, such as skin, is so far away from it.
        let skin = near / NEAR * 0.06;
        let (mut own, mut should) = (Vec::with_capacity(count), Vec::with_capacity(count));
        (0..=whole).all(|step| {
            own.clear();
            self.each(step as f32 / whole as f32, 0..count, |_, spot| {
                own.push(spot);
            });
            should.clear();
            should.extend_from_slice(&spots[step * count..][..count]);
            stand(joints, &mut own);
            stand(joints, &mut should);
            own.iter().zip(&should).all(|(a, b)| {
                let gap = Vec4::from(a.rotation) - Vec4::from(b.rotation);
                let other = Vec4::from(a.rotation) + Vec4::from(b.rotation);
                let turn = gap.length().min(other.length()) * 2.0;
                a.translation.distance(b.translation) + turn * skin < near
            })
        })
    }

    /// A name that finds this one, even if the model has its own one with the same name:
    /// `Walk`, or `mannequin:Walk` for one that was lent.
    pub fn full_name(&self) -> String {
        if self.from.is_empty() {
            self.name.clone()
        } else {
            format!("{}:{}", self.from, self.name)
        }
    }

    /// How many samples there are, without the one at the end. At least 1.
    pub fn steps(&self) -> usize {
        self.steps
    }

    /// How each joint moves.
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    /// The samples, [`stride`](Self::stride) in each step. A turn is a quaternion, and a place
    /// with its size is a part of [`Track::wide`] and [`Track::grows`] on each side of
    /// [`Track::still`]. All go from -1 to 1.
    pub fn samples(&self) -> &[[i16; 4]] {
        &self.samples
    }

    /// How many samples belong to one step.
    pub fn stride(&self) -> usize {
        self.stride
    }

    /// How many bytes it needs.
    pub fn bytes(&self) -> usize {
        let shapes: usize = self.shapes.iter().map(|(_, c)| c.bytes()).sum();
        size_of_val(&*self.tracks) + size_of_val(&*self.samples) + shapes
    }

    /// Mixes neighbouring samples for some joints. Their turns are not of length 1, so that they
    /// can be added up.
    #[inline]
    pub(crate) fn raw(
        &self,
        part: f32,
        joints: Range<usize>,
        mut each: impl FnMut(usize, Vec4, Vec3, f32),
    ) {
        let at = part.clamp(0.0, 1.0) * self.steps as f32;
        let step = (at as usize).min(self.steps - 1);
        let between = at - step as f32;
        let from = &self.samples[step * self.stride..][..self.stride];
        let to = &self.samples[(step + 1) * self.stride..][..self.stride];
        let mix = |at: u32| {
            let at = at as usize;
            unpack(from[at]) * (1.0 - between) + unpack(to[at]) * between
        };
        for (i, track) in self.tracks[joints].iter().enumerate() {
            let turn = if track.turn == NONE {
                track.still.rotation.into()
            } else {
                mix(track.turn)
            };
            let Spot {
                translation, scale, ..
            } = track.still;
            if track.place == NONE {
                each(i, turn, translation, scale);
            } else {
                let part = mix(track.place);
                let way = translation + track.wide * part.truncate();
                each(i, turn, way, scale + track.grows * part.w);
            }
        }
    }

    pub(crate) fn each(&self, part: f32, joints: Range<usize>, mut each: impl FnMut(usize, Spot)) {
        self.raw(part, joints, |joint, turn, translation, scale| {
            let spot = Spot {
                rotation: Quat::from_vec4(turn).normalize(),
                translation,
                scale,
            };
            each(joint, spot);
        });
    }

    /// The spot of one joint at a part of the movement, from 0 to 1, seen from the joint above.
    pub fn spot(&self, joint: usize, part: f32) -> Option<Spot> {
        let mut found = None;
        if joint < self.tracks.len() {
            self.each(part, joint..joint + 1, |_, spot| found = Some(spot));
        }
        found
    }
}
