//! What a sound is.

use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

use astra_engine_client::prelude::*;
use astra_engine_client::scene::{
    AddPart, Holds, Offer, Part, PartKind, Property, Settings, Value,
};
use astra_engine_client::script::Field;

/// The key of the part that makes a sound.
pub const SOUND: &str = "sound";

/// The files that can be played.
pub const ENDINGS: &[&str] = &["wav", "ogg", "flac", "mp3"];

/// Sounds that get louder and quieter together, as players set them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Mix {
    /// Steps, shots, and everything else that happens in the world. They wait while the game is
    /// paused.
    #[default]
    Effects,
    /// What people say. It waits while the game is paused.
    Voices,
    /// Music. It goes on while the game is paused.
    Music,
    /// The clicks of menus. They are heard while the game is paused.
    Interface,
}

impl Mix {
    pub(crate) const COUNT: usize = 4;
    /// All of them.
    pub const ALL: [Self; Self::COUNT] =
        [Self::Effects, Self::Voices, Self::Music, Self::Interface];

    pub(crate) fn waits_in_pause(self) -> bool {
        matches!(self, Self::Effects | Self::Voices)
    }
}

/// A sound that is played once, with [`Audible::play_sound`](crate::Audible::play_sound).
///
/// ```
/// use ae_gem_audio_client::Sound;
///
/// let step = Sound::new("sounds/step.wav").volume(0.4).varies(0.1).reach(15.0);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub(crate) file: String,
    pub(crate) volume: f32,
    pub(crate) speed: f32,
    pub(crate) varies: f32,
    pub(crate) mix: Mix,
    /// Where it is as loud as it can be, and where nothing is heard of it. Nothing if it is
    /// heard everywhere.
    pub(crate) range: Option<[f32; 2]>,
}

impl Sound {
    /// A file of the project. It is heard at the place of whoever plays it, up to 30 m away.
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            volume: 1.0,
            speed: 1.0,
            varies: 0.0,
            mix: Mix::Effects,
            range: Some([2.0, 30.0]),
        }
    }

    /// How loud it is. 1 is as in the file.
    #[must_use]
    pub fn volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    /// How fast it is played. 2 is twice as fast, and higher.
    #[must_use]
    pub fn speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    /// Makes it a little faster or slower each time, by at most this part, so that steps and
    /// shots do not sound like a machine. 0.1 is a good beginning.
    #[must_use]
    pub fn varies(mut self, part: f32) -> Self {
        self.varies = part;
        self
    }

    /// How many metres away it can be heard.
    #[must_use]
    pub fn reach(mut self, metres: f32) -> Self {
        self.range = Some([(metres / 15.0).max(0.1), metres.max(0.1)]);
        self
    }

    /// It is heard everywhere and from both sides, like the clicks of a menu.
    #[must_use]
    pub fn everywhere(mut self) -> Self {
        self.range = None;
        self
    }

    /// The group to which it belongs.
    #[must_use]
    pub fn mix(mut self, mix: Mix) -> Self {
        self.mix = mix;
        self
    }
}

impl From<&str> for Sound {
    fn from(file: &str) -> Self {
        Self::new(file)
    }
}

impl From<&SoundPath> for Sound {
    fn from(file: &SoundPath) -> Self {
        Self::new(file.0.as_str())
    }
}

/// A sound of the project that is chosen in the editor, as a field of a script. Nothing is heard
/// until then.
///
/// ```
/// use ae_gem_audio_client::{Audible, SoundPath};
/// use astra_engine_client::prelude::*;
///
/// script! {
///     /// Makes a sound when somebody runs into it.
///     struct Bell {
///         /// What is heard.
///         sound: SoundPath = SoundPath::NONE,
///     }
/// }
/// impl Script for Bell {
///     fn on_collision_enter(&mut self, me: &mut Me, _: &Collision) {
///         me.play_sound(&self.sound);
///     }
/// }
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SoundPath(pub String);

impl SoundPath {
    /// None, until one is chosen.
    pub const NONE: Self = Self(String::new());
}

impl Field for SoundPath {
    type End = ();

    fn holds(self, _: Option<RangeInclusive<()>>, _: &'static str) -> Holds {
        Holds::File(ENDINGS)
    }

    fn fits(holds: &Holds) -> bool {
        matches!(holds, Holds::File(_))
    }

    fn read(from: &Settings<'_>, key: &str) -> Self {
        Self(from.text(key).into())
    }

    fn value(&self) -> Value {
        Value::Text(self.0.clone())
    }
}

/// Something that makes a sound, such as a fire, a radio or an engine. The sound ends with it.
#[derive(Component, Clone, Debug, PartialEq)]
#[require(Playing)]
pub struct Speaker {
    /// The file. Nothing is heard without one.
    pub file: Option<Arc<Path>>,
    /// How loud it is. 1 is as in the file.
    pub volume: f32,
    /// How fast it is played. 2 is twice as fast, and higher.
    pub speed: f32,
    /// It begins again at its end.
    pub is_loop: bool,
    /// It begins as soon as it is there, and not only when a script says so.
    pub starts: bool,
    /// How many seconds of the file are over when it begins.
    pub from: f32,
    /// The group to which it belongs.
    pub mix: Mix,
    /// Up to where it is as loud as it can be, and from where on it is not heard, in metres.
    /// Nothing if it is heard everywhere.
    pub range: Option<[f32; 2]>,
}

/// Whether a [`Speaker`] is heard at the moment, or would be if somebody was near.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Playing {
    /// The number of its voice.
    pub(crate) voice: Option<u64>,
    /// Whether it has begun by itself.
    pub(crate) has_begun: bool,
}

const HERE: &str = "At its place";

const PROPERTIES: &[Property] = &[
    Property::new("file", "File", "What is heard.", Holds::File(ENDINGS)),
    Property::number(
        "volume",
        "Volume",
        "1 is as loud as the file.",
        1.0,
        (0.0, 4.0),
        "",
    ),
    Property::number(
        "speed",
        "Speed",
        "2 is twice as fast, and higher.",
        1.0,
        (0.05, 8.0),
        "",
    ),
    Property::new(
        "loops",
        "Again and again",
        "It begins again at its end.",
        Holds::Switch(true),
    ),
    Property::new(
        "starts",
        "At once",
        "It begins with the game. Otherwise a script says when.",
        Holds::Switch(true),
    ),
    Property::new(
        "mix",
        "Group",
        "Sounds of a group get louder and quieter together. Effects and voices wait while the \
         game is paused.",
        Holds::Choice(&["Effects", "Voices", "Music", "Interface"]),
    ),
    Property::new(
        "heard",
        "Heard",
        "At its place in the world, or everywhere, like music.",
        Holds::Choice(&[HERE, "Everywhere"]),
    ),
    Property::number(
        "near",
        "Loudest within",
        "Nearer than this it does not get louder.",
        2.0,
        (0.01, 10_000.0),
        "m",
    )
    .only("heard", &[HERE]),
    Property::number(
        "reach",
        "Heard up to",
        "From further away it is not heard.",
        30.0,
        (0.1, 100_000.0),
        "m",
    )
    .only("heard", &[HERE]),
];

fn speaker(set: &Settings<'_>, folder: &Path) -> Speaker {
    let file = set.text("file");
    let is_here = set.choice("heard") == HERE;
    Speaker {
        file: (!file.is_empty()).then(|| folder.join(file).into()),
        volume: set.number("volume"),
        speed: set.number("speed"),
        is_loop: set.switch("loops"),
        starts: set.switch("starts"),
        from: 0.0,
        mix: match set.choice("mix") {
            "Voices" => Mix::Voices,
            "Music" => Mix::Music,
            "Interface" => Mix::Interface,
            _ => Mix::Effects,
        },
        range: is_here.then(|| [set.number("near"), set.number("reach")]),
    }
}

/// Three circles, which look like a ball.
fn ball(radius: f32) -> Vec<Vec<Vec3>> {
    let circle = |place: fn(f32, f32) -> Vec3| {
        let points = (0..=48).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin_cos());
        points.map(|(s, c)| place(s * radius, c * radius)).collect()
    };
    vec![
        circle(|a, b| Vec3::new(a, 0.0, b)),
        circle(|a, b| Vec3::new(a, b, 0.0)),
        circle(|a, b| Vec3::new(0.0, a, b)),
    ]
}

pub(crate) fn add(app: &mut App) {
    let kind = PartKind::with(
        SOUND,
        "Sound",
        "Something that is heard, at its place or everywhere.",
        PROPERTIES,
        |world, entity, set, folder| {
            world.entity_mut(entity).insert(speaker(set, folder));
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(Speaker, Playing)>();
        },
    )
    .outlined(|world, entity| {
        let range = world.get::<Speaker>(entity).and_then(|s| s.range);
        range.map_or(vec![], |[_, reach]| ball(reach))
    });
    app.add_part(kind);
    let text = |text: &str| Value::Text(text.into());
    let music = Part::new(SOUND)
        .with("mix", text("Music"))
        .with("heard", text("Everywhere"));
    for (name, part) in [("Sound", Part::new(SOUND)), ("Music", music)] {
        app.add_offer(Offer {
            menu: "Sound",
            name,
            parts: vec![part],
        });
    }
}
