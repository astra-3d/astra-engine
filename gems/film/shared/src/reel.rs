//! What is in the file of a film.

use std::fmt;
use std::path::Path;

use ae_gem_animation::{How, Key, Keyed, at};
use astra_engine::math::EulerRot;
use astra_engine::prelude::*;
use astra_engine::scene::{ObjectId, Value};
use serde::{Deserialize, Serialize};

/// How files with films end.
pub const REEL: &str = "afilm";

/// The part and the setting with which [`Setting`] shows an object or hides it.
pub const SEEN: (&str, &str) = ("object", "seen");

/// The longest film, in seconds.
const LONGEST: f32 = 3600.0;

/// An object of the scene.
///
/// It is found by its number. If that one has another name by now, and somebody else has this
/// name, it is the other one: so a film also works in a scene that was made in the same way.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Who {
    /// Its number in the scene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object: Option<ObjectId>,
    /// Its name.
    pub name: String,
}

impl Who {
    /// An object with a number and a name.
    pub fn new(object: ObjectId, name: impl Into<String>) -> Self {
        Self {
            object: Some(object),
            name: name.into(),
        }
    }
}

/// A camera that is only in the film.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FilmCamera {
    /// Its name, that no other one of the film has.
    pub name: String,
    /// Where it is, in metres from the middle of the world, or from whom it follows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub place: Vec<Key<Vec3>>,
    /// How it is turned. It looks along -Z.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turn: Vec<Key<Quat>>,
    /// How much it sees from the bottom to the top, in degrees. Without a key 40.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub angle: Vec<Key<f32>>,
    /// It goes along with an object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<Who>,
    /// It is always turned to an object, whatever its keys say.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub looks_at: Option<Who>,
    /// How many metres above the place of that object it looks.
    #[serde(skip_serializing_if = "is_zero")]
    pub above: f32,
    /// How much it trembles, as if somebody held it. 1 is a calm hand.
    #[serde(skip_serializing_if = "is_zero")]
    pub shake: f32,
}

/// The angle of a [`FilmCamera`] without keys.
pub const ANGLE: f32 = 40.0;

/// A time in which one camera is seen.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Shot {
    /// When it begins, in seconds.
    pub at: f32,
    /// How long it is.
    pub long: f32,
    /// The name of the camera. That of the game, if it is empty.
    pub camera: String,
    /// It takes so many seconds to go over from the camera before. 0 is a cut.
    #[serde(skip_serializing_if = "is_zero")]
    pub blend: f32,
}

/// A movement that somebody does.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Take {
    /// When it begins, in seconds.
    pub at: f32,
    /// How long it is done.
    pub long: f32,
    /// The name of the movement.
    pub motion: String,
    /// How fast it is.
    #[serde(skip_serializing_if = "is_one")]
    pub speed: f32,
    /// It takes so many seconds to go over to it, and back.
    pub fade: f32,
    /// It begins again at its end.
    pub repeats: bool,
}

impl Default for Take {
    fn default() -> Self {
        Self {
            at: 0.0,
            long: 2.0,
            motion: String::new(),
            speed: 1.0,
            fade: 0.3,
            repeats: false,
        }
    }
}

/// A value of a [`Setting`] at a time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Set {
    /// In seconds.
    pub at: f32,
    /// The value.
    pub to: Value,
    /// How numbers, places and colours go on from here. Everything else jumps.
    #[serde(default, skip_serializing_if = "is_soft")]
    pub how: How,
}

/// A setting of a part that changes, such as how bright a lamp is.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Setting {
    /// The key of the part, or `object` as in [`SEEN`].
    pub part: String,
    /// The key of the setting.
    pub key: String,
    /// Its values.
    pub keys: Vec<Set>,
}

/// What an object does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Actor {
    /// Which object.
    pub who: Who,
    /// Its scripts wait during the film, and those of everything inside of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub waits: bool,
    /// Where it is, in metres from the middle of the world.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub place: Vec<Key<Vec3>>,
    /// How it is turned.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub turn: Vec<Key<Quat>>,
    /// How large it is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub size: Vec<Key<Vec3>>,
    /// The movements of its body. One that begins later wins.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub takes: Vec<Take>,
    /// Movements that only its face does.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub faces: Vec<Take>,
    /// Settings of its parts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub settings: Vec<Setting>,
}

/// A sound.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Noise {
    /// When it begins, in seconds.
    pub at: f32,
    /// It is ended after so many seconds.
    pub long: f32,
    /// The path of its file in the project.
    pub file: String,
    /// How loud it is. 1 is as in the file.
    #[serde(skip_serializing_if = "is_one")]
    pub volume: f32,
    /// It is heard from an object. Otherwise everywhere, like music.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<Who>,
}

impl Default for Noise {
    fn default() -> Self {
        Self {
            at: 0.0,
            long: 2.0,
            file: String::new(),
            volume: 1.0,
            from: None,
        }
    }
}

/// An effect, such as smoke.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spark {
    /// When it begins, in seconds.
    pub at: f32,
    /// It is ended after so many seconds.
    pub long: f32,
    /// The path of its file in the project.
    pub file: String,
    /// It follows an object.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Who>,
    /// Where it is, in metres from the middle of the world, or from that object.
    pub place: [f32; 3],
    /// How large its particles are. 1 is as in the file.
    #[serde(skip_serializing_if = "is_one")]
    pub size: f32,
}

impl Default for Spark {
    fn default() -> Self {
        Self {
            at: 0.0,
            long: 2.0,
            file: String::new(),
            on: None,
            place: [0.0; 3],
            size: 1.0,
        }
    }
}

/// A moment that scripts are told about.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mark {
    /// In seconds.
    pub at: f32,
    /// What they hear.
    pub name: String,
}

/// A film as in its file, which ends with `.afilm`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reel {
    /// How long it is.
    pub seconds: f32,
    /// It begins again at its end.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub repeats: bool,
    /// Afterwards everything is where and how it was before.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub goes_back: bool,
    /// The cameras.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cameras: Vec<FilmCamera>,
    /// Which camera is seen when.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub shots: Vec<Shot>,
    /// Who does what.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub actors: Vec<Actor>,
    /// What is heard.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Noise>,
    /// Smoke, sparks and the like.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Spark>,
    /// What scripts are told.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub marks: Vec<Mark>,
}

impl Default for Reel {
    fn default() -> Self {
        Self {
            seconds: 10.0,
            repeats: false,
            goes_back: false,
            cameras: Vec::new(),
            shots: Vec::new(),
            actors: Vec::new(),
            sounds: Vec::new(),
            effects: Vec::new(),
            marks: Vec::new(),
        }
    }
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde wants it")]
fn is_zero(number: &f32) -> bool {
    *number == 0.0
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde wants it")]
fn is_one(number: &f32) -> bool {
    *number == 1.0
}

#[expect(clippy::trivially_copy_pass_by_ref, reason = "serde wants it")]
fn is_soft(how: &How) -> bool {
    *how == How::Soft
}

/// Why a film cannot be used.
#[derive(Debug)]
#[non_exhaustive]
pub enum ReelError {
    /// The file cannot be read.
    Io(std::io::Error),
    /// It is not a film.
    Format(serde_json::Error),
    /// A number is not one, or its length is not possible.
    Number,
}

impl fmt::Display for ReelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(f, "the film cannot be read: {error}"),
            Self::Format(error) => write!(f, "this is not a film: {error}"),
            Self::Number => write!(f, "a time or a number of the film is not possible"),
        }
    }
}

impl std::error::Error for ReelError {}

/// Whether something with a beginning and a length goes on at a time.
pub(crate) fn is_on(time: f32, from: f32, long: f32) -> bool {
    time >= from && time < from + long
}

/// Which camera is seen: the one before with the part of the one now, from 0 to 1. None is that of
/// the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    /// The camera before, while one goes over to the other.
    pub before: Option<Option<usize>>,
    /// The camera.
    pub now: Option<usize>,
    /// How much of it is seen.
    pub part: f32,
}

impl Reel {
    /// Reads a file.
    ///
    /// # Errors
    ///
    /// If it is not there or not a film.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, ReelError> {
        Self::from_text(&std::fs::read_to_string(path).map_err(ReelError::Io)?)
    }

    /// Reads the text of a file.
    ///
    /// # Errors
    ///
    /// If it is not a film.
    pub fn from_text(text: &str) -> Result<Self, ReelError> {
        let mut reel: Self = serde_json::from_str(text).map_err(ReelError::Format)?;
        if !reel.is_possible() {
            return Err(ReelError::Number);
        }
        reel.sort();
        Ok(reel)
    }

    /// The text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Puts everything in the order of its time, as [`Film`](crate::Film) needs it.
    pub fn sort(&mut self) {
        fn keys<T: Keyed>(keys: &mut [Key<T>]) {
            keys.sort_by(|a, b| a.at.total_cmp(&b.at));
        }
        for camera in &mut self.cameras {
            keys(&mut camera.place);
            keys(&mut camera.turn);
            keys(&mut camera.angle);
        }
        for actor in &mut self.actors {
            keys(&mut actor.place);
            keys(&mut actor.turn);
            keys(&mut actor.size);
            for setting in &mut actor.settings {
                setting.keys.sort_by(|a, b| a.at.total_cmp(&b.at));
            }
        }
    }

    fn is_possible(&self) -> bool {
        fn keys<T: Keyed>(keys: &[Key<T>]) -> bool {
            keys.iter().all(|k| k.at >= 0.0 && k.to.parts().is_finite())
        }
        let time = |at: f32, long: f32| at.is_finite() && at >= 0.0 && long.is_finite();
        let value = |v: &Value| match v {
            Value::Number(v) => v.is_finite(),
            Value::Vector(v) => v.iter().all(|v| v.is_finite()),
            _ => true,
        };
        let cameras = self
            .cameras
            .iter()
            .all(|c| keys(&c.place) && keys(&c.turn) && keys(&c.angle));
        let actors = self.actors.iter().all(|a| {
            let mut takes = a.takes.iter().chain(&a.faces);
            let mut set = a.settings.iter().flat_map(|s| &s.keys);
            keys(&a.place)
                && keys(&a.turn)
                && keys(&a.size)
                && takes.all(|t| time(t.at, t.long))
                && set.all(|s| time(s.at, 0.0) && value(&s.to))
        });
        (0.05..=LONGEST).contains(&self.seconds)
            && cameras
            && actors
            && self.shots.iter().all(|s| time(s.at, s.long))
            && self.sounds.iter().all(|s| time(s.at, s.long))
            && self.effects.iter().all(|s| time(s.at, s.long))
            && self.marks.iter().all(|m| time(m.at, 0.0))
    }

    fn shot(&self, time: f32) -> Option<&Shot> {
        let on = self.shots.iter().filter(|s| is_on(time, s.at, s.long));
        on.max_by(|a, b| a.at.total_cmp(&b.at))
    }

    /// The number of a camera.
    pub fn camera(&self, name: &str) -> Option<usize> {
        self.cameras.iter().position(|c| c.name == name)
    }

    /// Which camera is seen at a time. None if it is that of the game all the time.
    pub fn seen(&self, time: f32) -> Option<Seen> {
        // The last picture belongs to the film.
        let time = time.min(self.seconds - 1e-3);
        let shot = self.shot(time)?;
        let now = self.camera(&shot.camera);
        let since = time - shot.at;
        let blend = shot.blend.min(shot.long);
        if since >= blend || blend <= 0.0 {
            return Some(Seen {
                before: None,
                now,
                part: 1.0,
            });
        }
        let before = self
            .shot((shot.at - 1e-3).max(0.0))
            .filter(|b| b.at < shot.at);
        let part = since / blend;
        Some(Seen {
            before: Some(before.and_then(|b| self.camera(&b.camera))),
            now,
            part: part * part * (3.0 - 2.0 * part),
        })
    }
}

impl FilmCamera {
    /// Where it is, how it is turned, and its angle in degrees. `follows` and `looks_at` are where
    /// those objects are, if they are there.
    pub fn pose(
        &self,
        time: f32,
        follows: Option<Vec3>,
        looks_at: Option<Vec3>,
    ) -> (Vec3, Quat, f32) {
        let mut place = at(&self.place, time, None).unwrap_or_default();
        place += follows.unwrap_or_default();
        let mut turn = at(&self.turn, time, None).unwrap_or_default();
        let goal = looks_at.map(|p| p + Vec3::Y * self.above);
        if let Some(goal) = goal.filter(|g| g.distance_squared(place) > 1e-6) {
            turn = Transform::at(place).looking_at(goal).rotation;
        }
        if self.shake != 0.0 {
            // Waves that never meet in the same way again, so it is always the same film.
            let wave = |a: f32, b: f32, c: f32| {
                (time * a + c).sin() * 0.6 + (time * b + c * 2.0).sin() * 0.4
            };
            let turned = Vec3::new(
                wave(2.3, 5.1, 0.4),
                wave(1.9, 4.3, 1.7),
                wave(1.4, 3.7, 2.9) * 0.6,
            );
            let [x, y, z] = (turned * self.shake * 0.35_f32.to_radians()).to_array();
            turn *= Quat::from_euler(EulerRot::XYZ, x, y, z);
            let moved = Vec3::new(wave(1.7, 3.9, 3.3), wave(2.1, 4.7, 5.2), 0.0);
            place += turn * moved * self.shake * 0.006;
        }
        let angle = at(&self.angle, time, None).unwrap_or(ANGLE);
        (place, turn, angle.clamp(1.0, 170.0))
    }
}

impl Setting {
    /// The value at a time. None without keys.
    pub fn at(&self, time: f32) -> Option<Value> {
        let next = self.keys.partition_point(|k| k.at <= time);
        let Some(from) = next.checked_sub(1).map(|i| &self.keys[i]) else {
            return self.keys.first().map(|k| k.to.clone());
        };
        let Some(to) = self.keys.get(next) else {
            return Some(from.to.clone());
        };
        // The curve needs only the keys around it.
        let near = next.saturating_sub(2)..(next + 2).min(self.keys.len());
        let near = &self.keys[near];
        fn curve<T: Keyed>(keys: &[Set], time: f32, is: fn(&Value) -> Option<T>) -> Option<T> {
            let mut few = [None; 4];
            for (into, key) in few.iter_mut().zip(keys) {
                let (at, to, how) = (key.at, is(&key.to)?, key.how);
                *into = Some(Key { at, to, how });
            }
            let first = few[0]?;
            let few = few.map(|key| key.unwrap_or(first));
            at(&few[..keys.len()], time, None)
        }
        let number = |v: &Value| match v {
            Value::Number(v) => Some(*v),
            _ => None,
        };
        let vector = |v: &Value| match v {
            Value::Vector(v) => Some(Vec3::from(*v)),
            _ => None,
        };
        Some(match (&from.to, &to.to) {
            (Value::Number(_), Value::Number(_)) => {
                curve(near, time, number).map_or(from.to.clone(), Value::Number)
            }
            (Value::Vector(_), Value::Vector(_)) => {
                let value = curve(near, time, vector);
                value.map_or(from.to.clone(), |v| Value::Vector(v.into()))
            }
            _ => from.to.clone(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_film_stays_the_same_in_its_file() {
        let key = |at: f32, x: f32| Key {
            at,
            to: Vec3::X * x,
            how: How::Even,
        };
        let reel = Reel {
            cameras: vec![FilmCamera {
                name: "Wide".into(),
                place: vec![key(1.0, 2.0), key(0.0, 1.0)],
                follows: Some(Who::new(ObjectId(3), "Knight")),
                ..FilmCamera::default()
            }],
            actors: vec![Actor {
                who: Who::new(ObjectId(4), "Lamp"),
                settings: vec![Setting {
                    part: "light".into(),
                    key: "strength".into(),
                    keys: vec![Set {
                        at: 0.5,
                        to: 3.0.into(),
                        how: How::Hold,
                    }],
                }],
                ..Actor::default()
            }],
            ..Reel::default()
        };
        let read = Reel::from_text(&reel.to_text()).unwrap();
        assert_eq!(read.cameras[0].place, [key(0.0, 1.0), key(1.0, 2.0)]);
        assert_eq!(read.actors, reel.actors);
        assert_eq!(Reel::from_text(&read.to_text()).unwrap(), read);
        for wrong in [
            r#"{"seconds":0}"#,
            r#"{"film":1}"#,
            "",
            r#"{"seconds":1e9}"#,
        ] {
            assert!(Reel::from_text(wrong).is_err(), "{wrong}");
        }
    }

    #[test]
    fn settings_go_on_smoothly_and_texts_jump() {
        let set = |at: f32, to: Value| Set {
            at,
            to,
            how: How::Soft,
        };
        let mut setting = Setting {
            keys: vec![
                set(0.0, 0.0.into()),
                set(1.0, 1.0.into()),
                set(2.0, 1.0.into()),
            ],
            ..Setting::default()
        };
        assert_eq!(setting.at(1.0), Some(1.0.into()));
        let Some(Value::Number(half)) = setting.at(0.5) else {
            panic!("it is a number");
        };
        assert!((0.3..0.8).contains(&half), "{half}");
        assert_eq!(setting.at(1.5), Some(1.0.into()));
        setting.keys = vec![set(0.0, "Hello".into()), set(1.0, "Goodbye".into())];
        assert_eq!(setting.at(0.99), Some("Hello".into()));
        assert_eq!(setting.at(5.0), Some("Goodbye".into()));
    }

    #[test]
    fn a_shot_goes_over_from_the_one_before() {
        let shot = |at: f32, camera: &str, blend: f32| Shot {
            at,
            long: 2.0,
            camera: camera.into(),
            blend,
        };
        let camera = |name: &str| FilmCamera {
            name: name.into(),
            ..FilmCamera::default()
        };
        let reel = Reel {
            cameras: vec![camera("A"), camera("B")],
            shots: vec![shot(1.0, "A", 0.5), shot(3.0, "B", 1.0)],
            ..Reel::default()
        };
        assert_eq!(reel.seen(0.5), None);
        // From the camera of the game.
        assert_eq!(reel.seen(1.1).unwrap().before, Some(None));
        let whole = Seen {
            before: None,
            now: Some(0),
            part: 1.0,
        };
        assert_eq!(reel.seen(2.0), Some(whole));
        let half = reel.seen(3.5).unwrap();
        assert_eq!((half.before, half.now), (Some(Some(0)), Some(1)));
        assert!((half.part - 0.5).abs() < 1e-3);
        assert_eq!(reel.seen(5.0), None);
    }
}
