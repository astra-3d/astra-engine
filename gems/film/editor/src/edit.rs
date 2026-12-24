//! Changes of a film, without a window.

use std::any::Any;
use std::collections::BTreeSet;

use ae_gem_animation::{How, Key, Keyed, SAME, set};
use ae_gem_film::{Mark as Moment, Noise, Reel, Set, Shot, Spark, Take};
use astra_engine_client::math::{EulerRot, Quat};
use astra_engine_client::scene::Value;

/// The shortest block, in seconds.
const SHORTEST: f32 = 0.05;

/// A line of the timeline.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Track {
    Shots,
    /// The keys of a camera, by its number.
    Camera(usize),
    /// Where an actor is, by its number.
    Place(usize),
    /// The movements of its body.
    Body(usize),
    Face(usize),
    /// The number of an actor, and of a setting.
    Setting(usize, usize),
    /// All sounds of a file.
    Sounds(String),
    Effects(String),
    Marks,
}

/// A block by its number in the film, or a key by its time.
pub type Mark = (Track, u32);

/// Something on a line, as it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub id: u32,
    pub at: f32,
    /// None for a key.
    pub long: Option<f32>,
    pub name: String,
    pub how: How,
}

impl Track {
    pub fn id(&self) -> String {
        match self {
            Self::Shots => "shots".into(),
            Self::Camera(i) => format!("camera {i}"),
            Self::Place(i) => format!("place {i}"),
            Self::Body(i) => format!("body {i}"),
            Self::Face(i) => format!("face {i}"),
            Self::Setting(i, j) => format!("setting {i} {j}"),
            Self::Sounds(file) => format!("sounds {file}"),
            Self::Effects(file) => format!("effects {file}"),
            Self::Marks => "marks".into(),
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        let (kind, rest) = id.split_once(' ').unwrap_or((id, ""));
        let number = || rest.parse().ok();
        Some(match kind {
            "shots" => Self::Shots,
            "camera" => Self::Camera(number()?),
            "place" => Self::Place(number()?),
            "body" => Self::Body(number()?),
            "face" => Self::Face(number()?),
            "setting" => {
                let (i, j) = rest.split_once(' ')?;
                Self::Setting(i.parse().ok()?, j.parse().ok()?)
            }
            "sounds" => Self::Sounds(rest.into()),
            "effects" => Self::Effects(rest.into()),
            "marks" => Self::Marks,
            _ => return None,
        })
    }

    /// The actor that it belongs to.
    pub fn actor(&self) -> Option<usize> {
        match self {
            Self::Place(i) | Self::Body(i) | Self::Face(i) | Self::Setting(i, _) => Some(*i),
            _ => None,
        }
    }

    /// Whether there is still something like it in the film.
    pub fn is_in(&self, reel: &Reel) -> bool {
        match self {
            Self::Shots | Self::Marks => true,
            Self::Camera(i) => *i < reel.cameras.len(),
            Self::Place(i) | Self::Body(i) | Self::Face(i) => *i < reel.actors.len(),
            Self::Setting(i, j) => reel.actors.get(*i).is_some_and(|a| *j < a.settings.len()),
            Self::Sounds(file) => reel.sounds.iter().any(|s| s.file == *file),
            Self::Effects(file) => reel.effects.iter().any(|s| s.file == *file),
        }
    }

    /// Whether there are keys on it, and not blocks or moments.
    pub fn has_keys(&self) -> bool {
        matches!(self, Self::Camera(_) | Self::Place(_) | Self::Setting(..))
    }
}

/// All lines. `can_move` says which actors have a line for movements even without one.
pub fn tracks(reel: &Reel, can_move: impl Fn(usize) -> bool) -> Vec<Track> {
    let mut all = vec![Track::Shots];
    all.extend((0..reel.cameras.len()).map(Track::Camera));
    for (i, actor) in reel.actors.iter().enumerate() {
        all.push(Track::Place(i));
        if !actor.takes.is_empty() || can_move(i) {
            all.push(Track::Body(i));
        }
        if !actor.faces.is_empty() {
            all.push(Track::Face(i));
        }
        all.extend((0..actor.settings.len()).map(|j| Track::Setting(i, j)));
    }
    let mut files = |files: &mut dyn Iterator<Item = &String>, of: fn(String) -> Track| {
        for file in files {
            let track = of(file.clone());
            if !all.contains(&track) {
                all.push(track);
            }
        }
    };
    files(&mut reel.sounds.iter().map(|s| &s.file), Track::Sounds);
    files(&mut reel.effects.iter().map(|s| &s.file), Track::Effects);
    all.push(Track::Marks);
    all
}

/// A time as the number of a key.
pub fn mark(at: f32) -> u32 {
    (at / SAME).round() as u32
}

/// Something with a beginning, and with a length unless it is a moment.
trait Block: Clone + 'static {
    fn times(&mut self) -> (&mut f32, Option<&mut f32>);
}
macro_rules! blocks {
    ($($kind:ty),*) => {$(
        impl Block for $kind {
            fn times(&mut self) -> (&mut f32, Option<&mut f32>) {
                (&mut self.at, Some(&mut self.long))
            }
        }
    )*};
}
blocks!(Shot, Take, Noise, Spark);
impl Block for Moment {
    fn times(&mut self) -> (&mut f32, Option<&mut f32>) {
        (&mut self.at, None)
    }
}

/// A list of blocks of any kind.
trait Blocks {
    fn times(&mut self) -> Vec<(&mut f32, Option<&mut f32>)>;
    fn keep(&mut self, is: &dyn Fn(u32) -> bool);
    /// Adds one of the same list as it was once, at another time. Returns its number.
    fn again(&mut self, from: &dyn Any, i: u32, at: f32) -> Option<u32>;
    fn any(&self) -> &dyn Any;
}
impl<T: Block> Blocks for Vec<T> {
    fn times(&mut self) -> Vec<(&mut f32, Option<&mut f32>)> {
        self.iter_mut().map(Block::times).collect()
    }
    fn keep(&mut self, is: &dyn Fn(u32) -> bool) {
        let mut i = 0;
        self.retain(|_| {
            i += 1;
            is(i - 1)
        });
    }
    fn again(&mut self, from: &dyn Any, i: u32, at: f32) -> Option<u32> {
        let mut new = from.downcast_ref::<Self>()?.get(i as usize)?.clone();
        *new.times().0 = at;
        self.push(new);
        u32::try_from(self.len() - 1).ok()
    }
    fn any(&self) -> &dyn Any {
        self
    }
}

/// Keys of any kind.
trait Keys {
    fn times(&self) -> Vec<(f32, How)>;
    fn keep(&mut self, is: &dyn Fn(f32) -> bool);
    /// Moves some keys. Others that are at the same time after it are gone.
    fn shift(&mut self, is: &dyn Fn(f32) -> bool, by: f32);
    fn set_how(&mut self, is: &dyn Fn(f32) -> bool, how: How);
    /// Adds those of the same list as it was once, some seconds later.
    fn again(&mut self, from: &dyn Any, is: &dyn Fn(f32) -> bool, by: f32);
    fn any(&self) -> &dyn Any;
}

/// A key of one kind.
trait Own: Clone + 'static {
    fn at(&self) -> f32;
    fn how(&mut self) -> &mut How;
    fn moved(&self, at: f32) -> Self;
}
impl<T: Keyed + 'static> Own for Key<T> {
    fn at(&self) -> f32 {
        self.at
    }
    fn how(&mut self) -> &mut How {
        &mut self.how
    }
    fn moved(&self, at: f32) -> Self {
        Self { at, ..*self }
    }
}
impl Own for Set {
    fn at(&self) -> f32 {
        self.at
    }
    fn how(&mut self) -> &mut How {
        &mut self.how
    }
    fn moved(&self, at: f32) -> Self {
        Self { at, ..self.clone() }
    }
}

/// Puts a key into a list, instead of one that is there already.
fn place<K: Own>(keys: &mut Vec<K>, key: K) {
    let next = keys.partition_point(|k| k.at() < key.at() - SAME);
    match keys.get_mut(next) {
        Some(old) if (old.at() - key.at()).abs() <= SAME => *old = key,
        _ => keys.insert(next, key),
    }
}

impl<K: Own> Keys for Vec<K> {
    fn times(&self) -> Vec<(f32, How)> {
        self.iter().map(|k| (k.at(), *k.clone().how())).collect()
    }
    fn keep(&mut self, is: &dyn Fn(f32) -> bool) {
        self.retain(|k| is(k.at()));
    }
    fn shift(&mut self, is: &dyn Fn(f32) -> bool, by: f32) {
        let (moved, left): (Self, Self) =
            std::mem::take(self).into_iter().partition(|k| is(k.at()));
        *self = left;
        for key in moved {
            place(self, key.moved((key.at() + by).max(0.0)));
        }
    }
    fn set_how(&mut self, is: &dyn Fn(f32) -> bool, how: How) {
        for key in self.iter_mut().filter(|k| is(k.at())) {
            *key.how() = how;
        }
    }
    fn again(&mut self, from: &dyn Any, is: &dyn Fn(f32) -> bool, by: f32) {
        let from = from.downcast_ref::<Self>().into_iter().flatten();
        for key in from.filter(|k| is(k.at())) {
            place(self, key.moved((key.at() + by).max(0.0)));
        }
    }
    fn any(&self) -> &dyn Any {
        self
    }
}

/// The blocks of a line. Those of other files are in the same list as those of its own.
fn blocks<'a>(reel: &'a mut Reel, track: &Track) -> Option<&'a mut dyn Blocks> {
    Some(match track {
        Track::Shots => &mut reel.shots,
        Track::Body(i) => &mut reel.actors.get_mut(*i)?.takes,
        Track::Face(i) => &mut reel.actors.get_mut(*i)?.faces,
        Track::Sounds(_) => &mut reel.sounds,
        Track::Effects(_) => &mut reel.effects,
        Track::Marks => &mut reel.marks,
        _ => return None,
    })
}

/// The keys of a line.
fn keys<'a>(reel: &'a mut Reel, track: &Track) -> Vec<&'a mut dyn Keys> {
    match track {
        Track::Camera(i) => reel.cameras.get_mut(*i).map_or(Vec::new(), |c| {
            vec![&mut c.place, &mut c.turn, &mut c.angle]
        }),
        Track::Place(i) => reel
            .actors
            .get_mut(*i)
            .map_or(Vec::new(), |a| vec![&mut a.place, &mut a.turn, &mut a.size]),
        Track::Setting(i, j) => {
            let actor = reel.actors.get_mut(*i);
            let set = actor.and_then(|a| a.settings.get_mut(*j));
            set.map_or(Vec::new(), |s| vec![&mut s.keys])
        }
        _ => Vec::new(),
    }
}

/// The name of a file without its folder and its ending.
pub fn short(file: &str) -> &str {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.split('.').next().unwrap_or(name)
}

/// What is on a line.
pub fn pieces(reel: &Reel, track: &Track) -> Vec<Piece> {
    fn list<T>(all: &[T], show: impl Fn(&T) -> Option<(f32, Option<f32>, String)>) -> Vec<Piece> {
        let piece = |(i, one): (usize, &T)| {
            let (at, long, name) = show(one)?;
            let id = u32::try_from(i).ok()?;
            let how = How::Soft;
            Some(Piece {
                id,
                at,
                long,
                name,
                how,
            })
        };
        all.iter().enumerate().filter_map(piece).collect()
    }
    let take = |t: &Take| Some((t.at, Some(t.long), t.motion.clone()));
    let actor = |i: &usize| reel.actors.get(*i);
    match track {
        Track::Shots => list(&reel.shots, |s| {
            let name = if s.camera.is_empty() {
                "Game"
            } else {
                &s.camera
            };
            Some((s.at, Some(s.long), name.to_owned()))
        }),
        Track::Body(i) => actor(i).map_or(Vec::new(), |a| list(&a.takes, take)),
        Track::Face(i) => actor(i).map_or(Vec::new(), |a| list(&a.faces, take)),
        Track::Sounds(file) => list(&reel.sounds, |s| {
            (s.file == *file).then(|| (s.at, Some(s.long), short(file).to_owned()))
        }),
        Track::Effects(file) => list(&reel.effects, |s| {
            (s.file == *file).then(|| (s.at, Some(s.long), short(file).to_owned()))
        }),
        Track::Marks => list(&reel.marks, |m| Some((m.at, None, m.name.clone()))),
        _ => {
            // Asking needs what changing does, and there are only a few keys.
            let mut own = part(reel, track);
            let times = keys(&mut own.0, &own.1);
            let mut times: Vec<_> = times.iter().flat_map(|k| k.times()).collect();
            times.sort_by(|a, b| a.0.total_cmp(&b.0));
            times.dedup_by_key(|(at, _)| mark(*at));
            let piece = |(at, how)| Piece {
                id: mark(at),
                at,
                long: None,
                name: String::new(),
                how,
            };
            times.into_iter().map(piece).collect()
        }
    }
}

/// A film with nothing but the keys of one line, and that line in it.
fn part(reel: &Reel, track: &Track) -> (Reel, Track) {
    let mut own = Reel::default();
    let track = match track {
        Track::Camera(i) => {
            own.cameras.extend(reel.cameras.get(*i).cloned());
            Track::Camera(0)
        }
        Track::Place(i) | Track::Setting(i, _) => {
            own.actors.extend(reel.actors.get(*i).cloned());
            match track {
                Track::Setting(_, j) => Track::Setting(0, *j),
                _ => Track::Place(0),
            }
        }
        _ => track.clone(),
    };
    (own, track)
}

fn lines(chosen: &BTreeSet<Mark>) -> BTreeSet<&Track> {
    chosen.iter().map(|(track, _)| track).collect()
}

fn holds<'a>(chosen: &'a BTreeSet<Mark>, track: &'a Track) -> impl Fn(f32) -> bool + 'a {
    move |at| chosen.contains(&(track.clone(), mark(at)))
}

/// Takes keys and blocks away.
pub fn remove(reel: &mut Reel, chosen: &BTreeSet<Mark>) {
    // Lines of several files share a list, whose numbers change with the first one.
    let (mut sounds, mut effects) = (BTreeSet::new(), BTreeSet::new());
    for track in lines(chosen) {
        for keys in keys(reel, track) {
            keys.keep(&|at| !holds(chosen, track)(at));
        }
        let own = chosen.iter().filter(|(t, _)| t == track).map(|(_, i)| *i);
        match track {
            Track::Sounds(_) => sounds.extend(own),
            Track::Effects(_) => effects.extend(own),
            _ => {
                let own: BTreeSet<u32> = own.collect();
                if let Some(blocks) = blocks(reel, track) {
                    blocks.keep(&|i| !own.contains(&i));
                }
            }
        }
    }
    Blocks::keep(&mut reel.sounds, &|i| !sounds.contains(&i));
    Blocks::keep(&mut reel.effects, &|i| !effects.contains(&i));
}

/// Moves keys and blocks by some seconds, as far as the film goes. Returns where they are then.
pub fn shift(reel: &mut Reel, chosen: &BTreeSet<Mark>, by: f32) -> BTreeSet<Mark> {
    let mut starts = Vec::new();
    for (track, id) in chosen {
        if track.has_keys() {
            starts.push(*id as f32 * SAME);
        } else if let Some(blocks) = blocks(reel, track) {
            starts.extend(blocks.times().get(*id as usize).map(|(at, _)| **at));
        }
    }
    let low = starts.iter().copied().fold(f32::INFINITY, f32::min);
    let high = starts.iter().copied().fold(0.0, f32::max);
    if !low.is_finite() {
        return chosen.clone();
    }
    let by = by.min(reel.seconds - high).max(-low);
    for track in lines(chosen) {
        for keys in keys(reel, track) {
            keys.shift(&holds(chosen, track), by);
        }
        if let Some(blocks) = blocks(reel, track) {
            for (i, (at, _)) in (0..).zip(blocks.times()) {
                if chosen.contains(&(track.clone(), i)) {
                    *at = (*at + by).max(0.0);
                }
            }
        }
    }
    let moved = |(track, id): &Mark| {
        let id = if track.has_keys() {
            mark((*id as f32 * SAME + by).max(0.0))
        } else {
            *id
        };
        (track.clone(), id)
    };
    chosen.iter().map(moved).collect()
}

/// Puts the beginning or the end of a block to a time.
pub fn stretch(reel: &mut Reel, (track, id): &Mark, is_start: bool, to: f32) {
    let to = to.clamp(0.0, reel.seconds);
    let Some(blocks) = blocks(reel, track) else {
        return;
    };
    let mut times = blocks.times();
    let Some((at, Some(long))) = times.get_mut(*id as usize) else {
        return;
    };
    let end = **at + **long;
    if is_start {
        **at = to.min(end - SHORTEST);
        **long = end - **at;
    } else {
        **long = (to - **at).max(SHORTEST);
    }
}

/// How keys go on.
pub fn set_how(reel: &mut Reel, chosen: &BTreeSet<Mark>, how: How) {
    for track in lines(chosen) {
        for keys in keys(reel, track) {
            keys.set_how(&holds(chosen, track), how);
        }
    }
}

/// Puts keys and blocks of a film, maybe the same one, to another time. The first of them comes
/// there. Returns the new ones.
pub fn paste(reel: &mut Reel, from: &Reel, chosen: &BTreeSet<Mark>, at: f32) -> BTreeSet<Mark> {
    let mut from = from.clone();
    let mut old = Vec::new();
    for (track, id) in chosen {
        let time = if track.has_keys() {
            Some(*id as f32 * SAME)
        } else {
            let blocks = blocks(&mut from, track);
            blocks.and_then(|b| b.times().get(*id as usize).map(|(at, _)| **at))
        };
        old.extend(time.map(|time| (track, *id, time)));
    }
    let first = old
        .iter()
        .map(|(.., time)| *time)
        .fold(f32::INFINITY, f32::min);
    let mut new = BTreeSet::new();
    for (track, id, time) in old {
        let to = time + at - first;
        if to > reel.seconds + SAME {
            continue;
        }
        if track.has_keys() {
            for (into, from) in keys(reel, track).into_iter().zip(keys(&mut from, track)) {
                into.again(from.any(), &|at| mark(at) == id, to - time);
                new.insert((track.clone(), mark(to)));
            }
        } else if let (Some(into), Some(from)) = (blocks(reel, track), blocks(&mut from, track)) {
            let id = into.again(from.any(), id, to);
            new.extend(id.map(|id| (track.clone(), id)));
        }
    }
    new
}

/// Takes away a line with everything about it.
pub fn forget(reel: &mut Reel, track: &Track) {
    match track {
        Track::Camera(i) if *i < reel.cameras.len() => {
            let camera = reel.cameras.remove(*i);
            reel.shots.retain(|s| s.camera != camera.name);
        }
        Track::Place(i) if *i < reel.actors.len() => _ = reel.actors.remove(*i),
        Track::Body(i) => reel
            .actors
            .get_mut(*i)
            .into_iter()
            .for_each(|a| a.takes.clear()),
        Track::Face(i) => reel
            .actors
            .get_mut(*i)
            .into_iter()
            .for_each(|a| a.faces.clear()),
        Track::Setting(i, j) => {
            let actor = reel.actors.get_mut(*i);
            if let Some(actor) = actor.filter(|a| *j < a.settings.len()) {
                actor.settings.remove(*j);
            }
        }
        Track::Sounds(file) => reel.sounds.retain(|s| s.file != *file),
        Track::Effects(file) => reel.effects.retain(|s| s.file != *file),
        _ => {}
    }
}

/// Gives a camera another name, also in the shots.
pub fn rename(reel: &mut Reel, i: usize, name: String) {
    let is_free = !name.is_empty() && reel.camera(&name).is_none();
    if let Some(camera) = reel.cameras.get_mut(i).filter(|_| is_free) {
        let old = std::mem::replace(&mut camera.name, name.clone());
        for shot in reel.shots.iter_mut().filter(|s| s.camera == old) {
            shot.camera.clone_from(&name);
        }
    }
}

/// A name for a new camera.
pub fn camera_name(reel: &Reel) -> String {
    let all = (1..).map(|i| format!("Camera {i}"));
    let mut free = all.filter(|name| reel.camera(name).is_none());
    free.next().unwrap_or_default()
}

/// How long a new block is, that begins at a time.
pub fn room(reel: &Reel, at: f32, wanted: f32) -> f32 {
    wanted.min(reel.seconds - at).max(SHORTEST)
}

/// Shows a camera from a time on, up to the next shot. One that goes on there ends.
pub fn cut(reel: &mut Reel, at: f32, camera: String) -> u32 {
    let next = reel
        .shots
        .iter()
        .map(|s| s.at)
        .filter(|b| *b > at + SHORTEST);
    let end = next.fold(reel.seconds, f32::min);
    for shot in &mut reel.shots {
        if shot.at < at && shot.at + shot.long > at {
            shot.long = at - shot.at;
        }
    }
    reel.shots.retain(|s| (s.at - at).abs() > SHORTEST);
    reel.shots.push(Shot {
        at,
        long: (end - at).max(SHORTEST),
        camera,
        blend: 0.0,
    });
    u32::try_from(reel.shots.len() - 1).unwrap_or(0)
}

/// Sets the value of a setting at a time.
pub fn set_value(keys: &mut Vec<Set>, at: f32, to: Value) {
    let old = keys.iter().rfind(|k| k.at <= at + SAME);
    let how = old.map_or(How::Soft, |k| k.how);
    place(keys, Set { at, to, how });
}

/// Sets a turn at a time.
pub fn set_turn(keys: &mut Vec<Key<Quat>>, at: f32, turn: Quat) {
    set(keys, at, turn.normalize());
}

pub fn angles(turn: Quat) -> [f32; 3] {
    let (y, x, z) = turn.to_euler(EulerRot::YXZ);
    [x, y, z].map(f32::to_degrees)
}
pub fn turn(angles: [f32; 3]) -> Quat {
    let [x, y, z] = angles.map(f32::to_radians);
    Quat::from_euler(EulerRot::YXZ, y, x, z)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ae_gem_film::{Actor, FilmCamera};
    use astra_engine_client::prelude::Vec3;

    fn reel() -> Reel {
        let mut place = Vec::new();
        set(&mut place, 1.0, Vec3::X);
        set(&mut place, 2.0, Vec3::Y);
        let noise = |at: f32, file: &str| Noise {
            at,
            file: file.into(),
            ..Noise::default()
        };
        let camera = |name: &str| FilmCamera {
            name: name.into(),
            place: place.clone(),
            ..FilmCamera::default()
        };
        let mut reel = Reel {
            cameras: vec![camera("A"), camera("B")],
            actors: vec![Actor {
                takes: vec![Take::default()],
                ..Actor::default()
            }],
            sounds: vec![
                noise(0.0, "a.wav"),
                noise(1.0, "b.wav"),
                noise(2.0, "a.wav"),
            ],
            ..Reel::default()
        };
        cut(&mut reel, 0.0, "A".into());
        cut(&mut reel, 4.0, "B".into());
        reel
    }

    fn all(marks: &[(Track, u32)]) -> BTreeSet<Mark> {
        marks.iter().cloned().collect()
    }

    #[test]
    fn every_line_is_found_by_its_id() {
        let mut reel = reel();
        reel.actors[0].faces.push(Take::default());
        reel.actors[0].settings.push(Default::default());
        let tracks = tracks(&reel, |_| false);
        assert_eq!(tracks.len(), 10);
        for track in tracks {
            assert_eq!(Track::from_id(&track.id()).as_ref(), Some(&track));
            assert!(track.is_in(&reel));
        }
    }

    #[test]
    fn a_cut_ends_the_shot_before() {
        let mut reel = reel();
        cut(&mut reel, 2.0, "B".into());
        let mut shots: Vec<_> = reel.shots.iter().map(|s| (s.at, s.long)).collect();
        shots.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(shots, [(0.0, 2.0), (2.0, 2.0), (4.0, 6.0)]);
    }

    #[test]
    fn keys_and_blocks_move_together_and_stay_in_the_film() {
        let mut reel = reel();
        let chosen = all(&[(Track::Camera(0), mark(1.0)), (Track::Shots, 1)]);
        let moved = shift(&mut reel, &chosen, -3.0);
        assert!(moved.contains(&(Track::Camera(0), 0)));
        assert_eq!(reel.cameras[0].place[0].at, 0.0);
        assert_eq!(reel.shots[1].at, 3.0);
        stretch(&mut reel, &(Track::Shots, 1), false, 99.0);
        assert_eq!(reel.shots[1].long, 7.0);
        stretch(&mut reel, &(Track::Shots, 1), true, 5.0);
        assert_eq!((reel.shots[1].at, reel.shots[1].long), (5.0, 5.0));
    }

    #[test]
    fn sounds_of_two_files_are_removed_at_once() {
        let mut reel = reel();
        let a = Track::Sounds("a.wav".into());
        assert_eq!(pieces(&reel, &a).len(), 2);
        let chosen = all(&[(a, 0), (Track::Sounds("b.wav".into()), 1)]);
        remove(&mut reel, &chosen);
        assert_eq!(reel.sounds.len(), 1);
        assert_eq!(reel.sounds[0].at, 2.0);
    }

    #[test]
    fn copies_come_to_another_time() {
        let mut reel = reel();
        let from = reel.clone();
        let chosen = all(&[(Track::Camera(1), mark(2.0)), (Track::Body(0), 0)]);
        let new = paste(&mut reel, &from, &chosen, 6.0);
        assert_eq!(new.len(), 2);
        assert_eq!(reel.actors[0].takes[1].at, 6.0);
        let key = reel.cameras[1].place[2];
        assert!((key.at - 8.0).abs() < SAME && key.to == Vec3::Y);
    }

    #[test]
    fn a_camera_takes_its_shots_along() {
        let mut reel = reel();
        rename(&mut reel, 0, "B".into());
        assert_eq!(reel.cameras[0].name, "A");
        rename(&mut reel, 0, "Wide".into());
        assert_eq!(reel.shots[0].camera, "Wide");
        forget(&mut reel, &Track::Camera(0));
        assert_eq!((reel.cameras.len(), reel.shots.len()), (1, 1));
    }
}
