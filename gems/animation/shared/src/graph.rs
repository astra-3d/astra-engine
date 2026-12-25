//! What a character does when: states, ways between them, and layers for parts of its body.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::Key;

/// The most movements that one state can mix.
pub const MOST_MIXED: usize = 12;

/// What is as in the beginning is left out of files.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// A graph as in its file, which is JSON and ends in `.agraph`.
///
/// ```
/// use ae_gem_animation::Graph;
///
/// let graph = Graph::from_text(
///     r#"{
///         "values": [{ "name": "armed" }],
///         "layers": [{
///             "states": [
///                 { "name": "Go", "fits": true, "does": { "line": {
///                     "by": "speed",
///                     "motions": [[0, "Idle"], [1.4, "Walk"], [5.8, "Jog_Fwd"]]
///                 } } },
///                 { "name": "Guard", "does": { "motion": "Sword_Idle" } }
///             ],
///             "ways": [
///                 { "from": ["Go"], "to": "Guard", "when": [{ "on": "armed" }] },
///                 { "from": ["Guard"], "to": "Go", "when": [{ "off": "armed" }] }
///             ]
///         }]
///     }"#,
/// );
/// assert!(graph.is_ok());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Graph {
    /// Numbers that scripts set, and that decide what happens. Those in [`Auto`] are there
    /// without being named here.
    #[serde(skip_serializing_if = "is_default")]
    pub values: Vec<GraphValue>,
    /// The first one moves the whole body. Each one after it goes over those before.
    pub layers: Vec<Layer>,
    /// What scripts are told at some place of a movement.
    #[serde(skip_serializing_if = "is_default")]
    pub events: Vec<Moment>,
    /// Values that movements set while they are seen.
    #[serde(skip_serializing_if = "is_default")]
    pub curves: Vec<Course>,
}

/// A number with a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GraphValue {
    /// Its name.
    pub name: String,
    /// What it is in the beginning.
    #[serde(skip_serializing_if = "is_default")]
    pub first: f32,
}

/// A number, or the name of a value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Much {
    /// Always the same.
    Fixed(f32),
    /// What the value is at the moment.
    Value(String),
}

impl Default for Much {
    fn default() -> Self {
        Self::Fixed(1.0)
    }
}

/// States of which one is on at a time, and the ways between them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Machine {
    /// The first one is on in the beginning.
    pub states: Vec<State>,
    /// The first one in the list that can be gone is taken.
    #[serde(skip_serializing_if = "is_default")]
    pub ways: Vec<Way>,
    /// Where an editor shows the ways that begin in every state.
    #[serde(skip_serializing_if = "is_default")]
    pub at: Option<[f32; 2]>,
}

/// What the body or a part of it does.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "LayerFile", into = "LayerFile")]
pub struct Layer {
    /// The joint that it moves, with all below it. The whole body if it is empty.
    pub joint: String,
    /// How much it counts, from 0 to 1.
    pub much: Much,
    /// If it is not empty, movements are added to what is there, as far as they differ from the
    /// beginning of this one. That is good for aiming, breathing and being hit.
    pub added_to: String,
    /// How much it counts for some joints with all below them, from 0 to 1. Of two that hold the
    /// same joint, the later one counts. So a blow can take the back a little, the chest more and
    /// the arms all the way, or leave the left arm out.
    pub shares: Vec<(String, f32)>,
    /// Its states.
    pub machine: Machine,
}

/// In a file, the states are beside the other settings.
#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct LayerFile {
    #[serde(skip_serializing_if = "is_default")]
    joint: String,
    #[serde(skip_serializing_if = "is_default")]
    much: Much,
    #[serde(skip_serializing_if = "is_default")]
    added_to: String,
    #[serde(skip_serializing_if = "is_default")]
    shares: Vec<(String, f32)>,
    states: Vec<State>,
    #[serde(skip_serializing_if = "is_default")]
    ways: Vec<Way>,
    #[serde(skip_serializing_if = "is_default")]
    at: Option<[f32; 2]>,
}

impl From<LayerFile> for Layer {
    fn from(file: LayerFile) -> Self {
        Self {
            joint: file.joint,
            much: file.much,
            added_to: file.added_to,
            shares: file.shares,
            machine: Machine {
                states: file.states,
                ways: file.ways,
                at: file.at,
            },
        }
    }
}

impl From<Layer> for LayerFile {
    fn from(layer: Layer) -> Self {
        Self {
            joint: layer.joint,
            much: layer.much,
            added_to: layer.added_to,
            shares: layer.shares,
            states: layer.machine.states,
            ways: layer.machine.ways,
            at: layer.machine.at,
        }
    }
}

/// Something that a character does until a way leads to another state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    /// Its name.
    pub name: String,
    /// Which movements it shows.
    #[serde(skip_serializing_if = "is_default")]
    pub does: Does,
    /// 2 is twice as fast.
    #[serde(skip_serializing_if = "is_default")]
    pub speed: Much,
    /// Left and right change places, so that a blow with the right hand is one with the left.
    #[serde(skip_serializing_if = "is_default")]
    pub mirrored: bool,
    /// Stops at the end, and does not begin again.
    #[serde(skip_serializing_if = "is_default")]
    pub once: bool,
    /// The movement is as fast as the feet have to be, by how fast the character goes.
    #[serde(skip_serializing_if = "is_default")]
    pub fits: bool,
    /// How far the root of the skeleton goes is told to scripts, and the shape stays.
    #[serde(skip_serializing_if = "is_default")]
    pub travels: bool,
    /// Where an editor shows it.
    #[serde(skip_serializing_if = "is_default")]
    pub at: Option<[f32; 2]>,
}

/// The movements of a state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    /// None. A layer leaves the body as it is, and the first one shows it at rest.
    #[default]
    Nothing,
    /// One movement.
    Motion(String),
    /// A mix of the two that are next to a value.
    Line {
        /// The value.
        by: String,
        /// At which value each movement is shown alone.
        motions: Vec<(f32, String)>,
    },
    /// A mix by two values, such as how fast it goes ahead and to the side.
    Plane {
        /// The values.
        by: [String; 2],
        /// At which values each movement is shown alone.
        motions: Vec<([f32; 2], String)>,
    },
    /// Chooses by itself, some times in a second, where in all of these to go on: at the moment
    /// that is most like the pose of now and the way that the character wants to go. Movements
    /// that go somewhere, turn, start and stop are best, and they can be minutes long. It is for
    /// the first layer, and the body needs two legs.
    Choose {
        /// The movements.
        motions: Vec<String>,
    },
    /// Has states of its own, such as jumping, flying and landing in "Air". It begins with the
    /// first one. Ways that begin here can be gone in each of them, and are asked before those
    /// inside.
    Inside(Machine),
    /// Nobody stays here: a place where ways meet. A way that leads here can only be gone if one
    /// that begins here can be gone too, and then both are gone at once. So what many ways ask
    /// has to be written only once.
    Junction,
}

/// A way from one state to another.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Way {
    /// The states in which it begins, or none for all of them.
    #[serde(skip_serializing_if = "is_default")]
    pub from: Vec<String>,
    /// The state to which it leads.
    pub to: String,
    /// All of these have to be so.
    #[serde(skip_serializing_if = "is_default")]
    pub when: Vec<Test>,
    /// It can be gone when so much of the movement is done. 1 is the end, and 2.5 is in the
    /// third time.
    #[serde(skip_serializing_if = "is_default")]
    pub after: Option<f32>,
    /// How many seconds it takes to go over.
    pub fade: f32,
}

impl Default for Way {
    fn default() -> Self {
        Self {
            from: Vec::new(),
            to: String::new(),
            when: Vec::new(),
            after: None,
            fade: 0.2,
        }
    }
}

/// Something that has to be so. The names are those of values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// The value is greater.
    Above(String, f32),
    /// The value is less.
    Below(String, f32),
    /// The value is not 0.
    On(String),
    /// The value is 0.
    Off(String),
    /// It was fired in this tick, see [`Figure::fire`](crate::Figure::fire).
    Fired(String),
    /// It has been in this state for so many seconds.
    For(f32),
    /// It is in a state inside of the one where the way begins, such as `Land`, or `Air/Land` for
    /// one that is deeper.
    In(String),
    /// The [moment](Moment) with this name goes on, such as the time in which the next blow can
    /// follow.
    During(String),
    /// One of these is so.
    Any(Vec<Test>),
    /// All of these are so.
    All(Vec<Test>),
    /// This is not so.
    Not(Box<Test>),
}

/// A place in a movement with a name, such as where a foot comes down, or a time from one place
/// to another, such as while a sword can hurt.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moment {
    /// The movement.
    pub motion: String,
    /// How much of it is done then, from 0 to 1.
    pub at: f32,
    /// Where it ends, if it goes on for a while.
    #[serde(skip_serializing_if = "is_default")]
    pub until: Option<f32>,
    /// What scripts hear.
    pub name: String,
}

/// What a value is in the course of a movement. The value goes over softly with the movement,
/// and is what scripts have set, or as in the beginning, while no movement says anything.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Course {
    /// The movement.
    pub motion: String,
    /// The value.
    pub value: String,
    /// What it is when so much of the movement is done, from 0 to 1.
    pub keys: Vec<Key<f32>>,
}

/// Values that nobody has to set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Auto {
    /// How fast it goes over the ground, in metres per second.
    Speed,
    /// How fast it goes to where it looks, less than 0 for backwards.
    Ahead,
    /// How fast it goes to its right.
    Aside,
    /// How fast it goes up.
    Climb,
    /// How fast it turns to its left, in degrees per second.
    Turn,
}

impl Auto {
    /// All of them.
    pub const ALL: [Self; 5] = [
        Self::Speed,
        Self::Ahead,
        Self::Aside,
        Self::Climb,
        Self::Turn,
    ];

    /// Its name in a graph.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Speed => "speed",
            Self::Ahead => "ahead",
            Self::Aside => "aside",
            Self::Climb => "climb",
            Self::Turn => "turn",
        }
    }
}

/// Why a graph could not be used.
#[derive(Debug)]
pub enum GraphError {
    /// The file cannot be read.
    Read(std::io::Error),
    /// The file is not a graph.
    Text(serde_json::Error),
    /// It names something that is not there: what it is, and the name.
    Unknown(&'static str, String),
    /// It cannot be played.
    Wrong(&'static str),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(e) => write!(f, "could not read the graph: {e}"),
            Self::Text(e) => write!(f, "the graph has a mistake: {e}"),
            Self::Unknown(what, name) => write!(
                f,
                "the graph names the {what} \"{name}\", which is not there"
            ),
            Self::Wrong(why) => write!(f, "the graph cannot be played: {why}"),
        }
    }
}

impl std::error::Error for GraphError {}

impl Graph {
    /// Reads a `.agraph` file.
    ///
    /// # Errors
    ///
    /// If it cannot be read or is not a graph.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, GraphError> {
        let text = std::fs::read_to_string(path).map_err(GraphError::Read)?;
        Self::from_text(&text)
    }

    /// The graph in a text.
    ///
    /// # Errors
    ///
    /// If it is not one.
    pub fn from_text(text: &str) -> Result<Self, GraphError> {
        serde_json::from_str(text).map_err(GraphError::Text)
    }

    /// The text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a graph can be written")
    }
}
