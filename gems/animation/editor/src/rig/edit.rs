//! Changes of keys, without a window.

use std::collections::BTreeSet;

use ae_gem_animation::{Clip, How, Key, Keyed, Motions, Moves, SAME, handle, set};
use astra_engine_client::math::{EulerRot, Quat};
use astra_engine_client::prelude::Vec3;

/// Something that can have keys.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Control {
    /// A hand or a foot that is held.
    Handle(String),
    Joint(String),
    Shape(String),
}

impl Control {
    pub fn name(&self) -> &str {
        match self {
            Self::Handle(name) | Self::Joint(name) | Self::Shape(name) => name,
        }
    }

    /// What a person reads.
    pub fn title(&self) -> String {
        match self {
            Self::Handle(name) => format!("Hold {name}"),
            _ => self.name().to_owned(),
        }
    }

    pub fn moves<'a>(&self, clip: &'a Clip) -> Option<&'a Moves> {
        match self {
            Self::Handle(name) => clip.handles.get(name),
            Self::Joint(name) => clip.joints.get(name),
            Self::Shape(_) => None,
        }
    }

    fn moves_mut<'a>(&self, clip: &'a mut Clip) -> Option<&'a mut Moves> {
        match self {
            Self::Handle(name) => Some(clip.handles.entry(name.clone()).or_default()),
            Self::Joint(name) => Some(clip.joints.entry(name.clone()).or_default()),
            Self::Shape(_) => None,
        }
    }
}

/// A key on the timeline: whose it is, and when. A turn and a place at the same time are one.
pub type Mark = (Control, u32);

/// A time as a part of a [`Mark`]: in units that are finer than keys can be beside each other.
pub fn mark(at: f32) -> u32 {
    (at / SAME).round() as u32
}

/// Everything that has keys: hands and feet, joints, and shapes.
pub fn controls(clip: &Clip) -> Vec<Control> {
    let handles = clip.handles.keys().cloned().map(Control::Handle);
    let joints = clip.joints.keys().cloned().map(Control::Joint);
    let shapes = clip.shapes.keys().cloned().map(Control::Shape);
    handles.chain(joints).chain(shapes).collect()
}

/// When a control has keys, and how it goes on from there.
pub fn times(clip: &Clip, control: &Control) -> Vec<(f32, How)> {
    let mut all: Vec<(f32, How)> = match control {
        Control::Shape(name) => {
            let keys = clip.shapes.get(name).into_iter().flatten();
            keys.map(|k| (k.at, k.how)).collect()
        }
        _ => {
            let moves = control.moves(clip).into_iter();
            let turns = moves.clone().flat_map(|m| &m.turns);
            let places = moves.flat_map(|m| &m.places);
            let turns = turns.map(|k| (k.at, k.how));
            turns.chain(places.map(|k| (k.at, k.how))).collect()
        }
    };
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    all.dedup_by_key(|(at, _)| mark(*at));
    all
}

/// Goes over the keys of everything that has some. What has none after it is taken away.
fn each(clip: &mut Clip, mut change: impl FnMut(&Control, &mut dyn Track)) {
    for (name, moves) in &mut clip.handles {
        let control = Control::Handle(name.clone());
        change(&control, &mut moves.turns);
        change(&control, &mut moves.places);
    }
    for (name, moves) in &mut clip.joints {
        let control = Control::Joint(name.clone());
        change(&control, &mut moves.turns);
        change(&control, &mut moves.places);
    }
    for (name, keys) in &mut clip.shapes {
        change(&Control::Shape(name.clone()), keys);
    }
    clip.handles.retain(|_, m| !m.is_empty());
    clip.joints.retain(|_, m| !m.is_empty());
    clip.shapes.retain(|_, k| !k.is_empty());
}

/// Keys of any kind.
trait Track {
    fn remove(&mut self, is: &dyn Fn(f32) -> bool);
    /// Moves some keys. Others that are at the same time after it are gone.
    fn shift(&mut self, is: &dyn Fn(f32) -> bool, to: &dyn Fn(f32) -> f32);
    fn set_how(&mut self, is: &dyn Fn(f32) -> bool, how: How);
}

impl<T: Keyed> Track for Vec<Key<T>> {
    fn remove(&mut self, is: &dyn Fn(f32) -> bool) {
        self.retain(|k| !is(k.at));
    }
    fn shift(&mut self, is: &dyn Fn(f32) -> bool, to: &dyn Fn(f32) -> f32) {
        let (moved, mut left): (Self, Self) = self.iter().copied().partition(|k| is(k.at));
        for key in moved {
            place(
                &mut left,
                Key {
                    at: to(key.at),
                    ..key
                },
            );
        }
        *self = left;
    }
    fn set_how(&mut self, is: &dyn Fn(f32) -> bool, how: How) {
        for key in self.iter_mut().filter(|k| is(k.at)) {
            key.how = how;
        }
    }
}

fn place<T: Keyed>(keys: &mut Vec<Key<T>>, key: Key<T>) {
    set(keys, key.at, key.to);
    if let Some(own) = keys.iter_mut().find(|k| (k.at - key.at).abs() <= SAME) {
        own.how = key.how;
    }
}

fn holds<'a>(chosen: &'a BTreeSet<Mark>, control: &'a Control) -> impl Fn(f32) -> bool + 'a {
    move |at| chosen.contains(&(control.clone(), mark(at)))
}

pub fn remove(clip: &mut Clip, chosen: &BTreeSet<Mark>) {
    each(clip, |control, track| track.remove(&holds(chosen, control)));
}

/// Takes away everything about a control.
pub fn forget(clip: &mut Clip, control: &Control) {
    match control {
        Control::Handle(name) => _ = clip.handles.remove(name),
        Control::Joint(name) => _ = clip.joints.remove(name),
        Control::Shape(name) => _ = clip.shapes.remove(name),
    }
}

/// Moves keys by some seconds, as far as the clip goes. Returns where they are then.
pub fn shift(clip: &mut Clip, chosen: &BTreeSet<Mark>, by: f32) -> BTreeSet<Mark> {
    let by = within(clip, chosen, by);
    each(clip, |control, track| {
        track.shift(&holds(chosen, control), &|at| (at + by).max(0.0));
    });
    let moved = |m: &u32| mark((*m as f32 * SAME + by).max(0.0));
    chosen.iter().map(|(c, m)| (c.clone(), moved(m))).collect()
}

/// How far keys can be moved, so that none leaves the clip.
fn within(clip: &Clip, chosen: &BTreeSet<Mark>, by: f32) -> f32 {
    let all = || chosen.iter().map(|(_, m)| *m as f32 * SAME);
    let (low, high) = (
        all().fold(f32::INFINITY, f32::min),
        all().fold(f32::NEG_INFINITY, f32::max),
    );
    if low > high {
        return 0.0;
    }
    by.min(clip.seconds - high).max(-low)
}

pub fn set_how(clip: &mut Clip, chosen: &BTreeSet<Mark>, how: How) {
    each(clip, |control, track| {
        track.set_how(&holds(chosen, control), how);
    });
}

/// Puts keys of a clip, maybe the same one, to another time. The first of them comes there, and
/// those that would come after the end are left out. Returns the new ones.
pub fn paste(clip: &mut Clip, from: &Clip, chosen: &BTreeSet<Mark>, at: f32) -> BTreeSet<Mark> {
    let first = chosen.iter().map(|(_, m)| *m).min().unwrap_or(0);
    let by = at - first as f32 * SAME;
    let mut new = BTreeSet::new();
    for (control, own) in chosen {
        let time = *own as f32 * SAME + by;
        if time > clip.seconds + SAME {
            continue;
        }
        let is = |k: f32| mark(k) == *own;
        if let Control::Shape(name) = control {
            let keys = from.shapes.get(name).into_iter().flatten();
            let to = clip.shapes.entry(name.clone()).or_default();
            keys.filter(|k| is(k.at))
                .for_each(|k| place(to, Key { at: time, ..*k }));
        } else if let (Some(moves), Some(to)) = (control.moves(from), control.moves_mut(clip)) {
            let turns = moves.turns.iter().filter(|k| is(k.at));
            turns.for_each(|k| place(&mut to.turns, Key { at: time, ..*k }));
            let places = moves.places.iter().filter(|k| is(k.at));
            places.for_each(|k| place(&mut to.places, Key { at: time, ..*k }));
        }
        new.insert((control.clone(), mark(time)));
    }
    new
}

/// How much of a control is set at a time: turn and place, or the value of a shape in x.
pub fn now(clip: &Clip, control: &Control, time: f32) -> (Quat, Vec3) {
    if let Control::Shape(name) = control {
        let keys = clip.shapes.get(name).map_or(&[][..], |k| k);
        let value = ae_gem_animation::at(keys, time, clip.round());
        return (Quat::IDENTITY, Vec3::X * value.unwrap_or(0.0));
    }
    let moves = control.moves(clip);
    moves.map_or((Quat::IDENTITY, Vec3::ZERO), |m| m.at(time, clip.round()))
}

pub fn set_turn(clip: &mut Clip, control: &Control, time: f32, turn: Quat) {
    if let Some(moves) = control.moves_mut(clip) {
        set(&mut moves.turns, time, turn.normalize());
    }
}

pub fn set_place(clip: &mut Clip, control: &Control, time: f32, place: Vec3) {
    if let Some(moves) = control.moves_mut(clip) {
        set(&mut moves.places, time, place);
    }
}

pub fn set_shape(clip: &mut Clip, name: &str, time: f32, value: f32) {
    let keys = clip.shapes.entry(name.to_owned()).or_default();
    set(keys, time, value);
}

/// Writes down how a control is now, so that it does not change before or after it.
pub fn add_key(clip: &mut Clip, control: &Control, time: f32) {
    let (turn, place) = now(clip, control, time);
    if let Control::Shape(name) = control {
        set_shape(clip, name, time, place.x);
        return;
    }
    let (has_turns, has_places) = control.moves(clip).map_or((false, false), |m| {
        (!m.turns.is_empty(), !m.places.is_empty())
    });
    let is_handle = matches!(control, Control::Handle(_));
    // A new handle begins with a place, and a new joint with a turn.
    if has_turns || (!is_handle && !has_places) {
        set_turn(clip, control, time, turn);
    }
    if has_places || (is_handle && !has_turns) {
        set_place(clip, control, time, place);
    }
}

/// Changes how long a clip takes. With `stretch` its keys go along.
pub fn set_seconds(clip: &mut Clip, seconds: f32, stretch: bool) {
    let much = seconds / clip.seconds;
    clip.seconds = seconds;
    if stretch {
        each(clip, |_, track| track.shift(&|_| true, &|at| at * much));
    } else {
        each(clip, |_, track| track.remove(&|at| at > seconds + SAME));
    }
}

/// A turn as three angles in degrees, and back.
pub fn angles(turn: Quat) -> [f32; 3] {
    let (y, x, z) = turn.to_euler(EulerRot::YXZ);
    [x, y, z].map(f32::to_degrees)
}
pub fn turn(angles: [f32; 3]) -> Quat {
    let [x, y, z] = angles.map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

/// Everything of a model that can have keys. Joints come in the order of the skeleton.
pub fn all(motions: &Motions) -> Vec<Control> {
    let handles = ae_gem_animation::HANDLES.into_iter();
    let handles = handles.filter(|h| handle(motions, h).is_some());
    let handles = handles.map(|h| Control::Handle(h.to_owned()));
    let mut names = BTreeSet::new();
    // Nodes without a name, and copies of one, cannot be found again.
    let joints = motions.joints.iter().map(|j| j.name.clone());
    let joints: Vec<_> = joints
        .filter(|name| !name.is_empty() && names.insert(name.clone()))
        .map(Control::Joint)
        .collect();
    let shapes = motions.shapes.iter().cloned().map(Control::Shape);
    handles.chain(joints).chain(shapes).collect()
}

/// The name for both sides of a shape of the face: `mouthSmile` for `mouthSmile_L`, if there is
/// one for the right side too.
pub fn both(names: &[String], name: &str) -> Option<String> {
    let sides = [["_L", "_R"], ["Left", "Right"]];
    sides.into_iter().find_map(|[left, right]| {
        let rest = name.strip_suffix(left).or(name.strip_suffix(right))?;
        // These two go to a side as a whole.
        let is_whole = ["jaw", "mouth"].contains(&rest.trim_end_matches('_'));
        let is_there = |side: &str| names.iter().any(|n| *n == format!("{rest}{side}"));
        (!is_whole && is_there(left) && is_there(right)).then(|| rest.to_owned())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> Clip {
        let mut clip = Clip::default();
        for (at, value) in [(0.0, 0.0), (0.4, 1.0), (1.0, 0.2)] {
            set_shape(&mut clip, "smile", at, value);
        }
        let head = Control::Joint("head".into());
        set_turn(&mut clip, &head, 0.4, Quat::from_rotation_x(0.5));
        clip
    }

    fn some(all: &[(&str, f32)]) -> BTreeSet<Mark> {
        let control = |name: &str| match name {
            "head" => Control::Joint(name.into()),
            _ => Control::Shape(name.into()),
        };
        all.iter().map(|(n, at)| (control(n), mark(*at))).collect()
    }

    fn at(clip: &Clip, name: &str) -> Vec<f32> {
        clip.shapes[name].iter().map(|k| k.at).collect()
    }

    #[test]
    fn keys_move_and_stay_in_the_clip() {
        let mut own = clip();
        let chosen = some(&[("smile", 0.4), ("head", 0.4)]);
        let moved = shift(&mut own, &chosen, 0.2);
        assert_eq!(moved, some(&[("smile", 0.6), ("head", 0.6)]));
        assert_eq!(at(&own, "smile"), [0.0, 0.6, 1.0]);
        // At the end it takes the place of the one that was there.
        shift(&mut own, &moved, 9.0);
        assert_eq!(at(&own, "smile"), [0.0, 1.0]);
        assert_eq!(own.shapes["smile"][1].to, 1.0);
        assert_eq!(times(&own, &Control::Joint("head".into())).len(), 1);
    }

    #[test]
    fn keys_are_copied_and_removed() {
        let mut own = clip();
        let copies = paste(
            &mut own,
            &clip(),
            &some(&[("smile", 0.0), ("smile", 0.4)]),
            0.5,
        );
        assert_eq!(copies, some(&[("smile", 0.5), ("smile", 0.9)]));
        assert_eq!(at(&own, "smile"), [0.0, 0.4, 0.5, 0.9, 1.0]);
        remove(&mut own, &copies);
        assert_eq!(own, clip());
        remove(&mut own, &some(&[("head", 0.4)]));
        assert!(own.joints.is_empty());
    }

    #[test]
    fn a_new_key_changes_nothing() {
        let mut own = clip();
        let smile = Control::Shape("smile".into());
        let before = now(&own, &smile, 0.2);
        add_key(&mut own, &smile, 0.2);
        assert_eq!(now(&own, &smile, 0.2), before);
        set_seconds(&mut own, 2.0, true);
        assert_eq!(at(&own, "smile"), [0.0, 0.4, 0.8, 2.0]);
        set_seconds(&mut own, 1.0, false);
        assert_eq!(at(&own, "smile"), [0.0, 0.4, 0.8]);
    }

    #[test]
    fn both_sides_have_a_name() {
        let names = ["smile_L", "smile_R", "jawLeft", "jawRight", "puff_L"].map(String::from);
        let all = names.each_ref().map(|n| both(&names, n));
        let smile = Some("smile".to_owned());
        assert_eq!(all, [smile.clone(), smile, None, None, None]);
    }

    #[test]
    fn angles_come_back() {
        let own = [20.0, -100.0, 45.0];
        let back = angles(turn(own));
        assert!(own.iter().zip(back).all(|(a, b)| (a - b).abs() < 1e-3));
    }
}
