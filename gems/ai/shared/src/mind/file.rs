//! What is in a `.abehaviour` file.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// How deep states can be inside of each other.
pub const DEEPEST: usize = 6;

/// What is as in the beginning is left out of files.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// What somebody or something does when, as in its file, which is JSON and ends in
/// `.abehaviour`.
///
/// ```
/// use ae_gem_ai::mind::Behaviour;
///
/// let guard = Behaviour::from_text(
///     r#"{
///         "values": [{ "name": "life", "first": 10 }],
///         "states": [
///             { "name": "Walk", "does": [{ "do": "wander", "radius": 8 }] },
///             { "name": "Fight" },
///             { "name": "Chase", "inside": "Fight", "does": [{ "do": "go to", "to": "enemy" }] },
///             { "name": "Rest", "inside": "Fight", "does": [{ "do": "wait", "seconds": 1 }] }
///         ],
///         "ways": [
///             { "from": ["Walk"], "to": "Fight", "when": [{ "on": "enemy" }] },
///             { "from": ["Fight"], "to": "Walk", "when": [{ "off": "enemy" }] },
///             { "from": ["Chase"], "to": "Rest" },
///             { "from": ["Rest"], "to": "Chase" }
///         ]
///     }"#,
/// );
/// assert!(guard.is_ok());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Behaviour {
    /// What it remembers.
    #[serde(skip_serializing_if = "is_default")]
    pub values: Vec<Own>,
    /// How it chooses the first of the outermost states.
    #[serde(skip_serializing_if = "is_default")]
    pub begins: Begins,
    /// All states, also those inside of others.
    pub states: Vec<State>,
    /// The first one in the list that can be gone is taken. Those of an outer state come before
    /// those of the states inside of it.
    #[serde(skip_serializing_if = "is_default")]
    pub ways: Vec<Way>,
    /// Where an editor shows the ways that begin in every state.
    #[serde(skip_serializing_if = "is_default")]
    pub at: Option<[f32; 2]>,
}

/// Something that a behaviour remembers under a name.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Own {
    /// Its name.
    pub name: String,
    /// What it is.
    #[serde(skip_serializing_if = "is_default")]
    pub holds: Holds,
    /// The number that it is in the beginning.
    #[serde(skip_serializing_if = "is_default")]
    pub first: f32,
    /// How much more it gets in a second, such as hunger, or less than 0 for what goes by.
    #[serde(skip_serializing_if = "is_default")]
    pub drifts: f32,
    /// It never gets less than this.
    #[serde(skip_serializing_if = "is_default")]
    pub low: Option<f32>,
    /// It never gets more than this.
    #[serde(skip_serializing_if = "is_default")]
    pub high: Option<f32>,
    /// Who has it together.
    #[serde(skip_serializing_if = "is_default")]
    pub whose: Whose,
}

/// What a value can be.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Holds {
    /// A number, or on and off, which are 1 and 0.
    #[default]
    Number,
    /// An object or a place, or nothing.
    Target,
}

/// Who shares a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Whose {
    /// Everybody has one of their own.
    #[default]
    Own,
    /// All of a [`Squad`](crate::Squad) have it together.
    Squad,
    /// There is only one in the world, such as whether the power is on.
    World,
}

/// How the first of several states is chosen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Begins {
    /// The first in the list.
    #[default]
    First,
    /// The one with the highest score. It goes on looking, and changes to another one if that is
    /// clearly better.
    Best,
    /// Any of them.
    Random,
    /// The one in which it was the last time.
    Last,
}

/// Something that it does until a way leads to another state.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct State {
    /// Its name. No other one has the same.
    pub name: String,
    /// The state that it is a part of, or nothing.
    #[serde(skip_serializing_if = "is_default")]
    pub inside: String,
    /// How it chooses the first of the states inside of it.
    #[serde(skip_serializing_if = "is_default")]
    pub begins: Begins,
    /// What it does, one after the other.
    #[serde(skip_serializing_if = "is_default")]
    pub does: Vec<Task>,
    /// When all is done, it begins again.
    #[serde(skip_serializing_if = "is_default")]
    pub again: bool,
    /// How much it matters, if the best one is chosen. These are multiplied.
    #[serde(skip_serializing_if = "is_default")]
    pub score: Vec<Score>,
    /// Another file whose states are inside of it.
    #[serde(skip_serializing_if = "is_default")]
    pub file: String,
    /// Where an editor shows it.
    #[serde(skip_serializing_if = "is_default")]
    pub at: Option<[f32; 2]>,
}

/// Something to do, by the name of a [`TaskKind`](super::TaskKind), and what that is set to.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Task {
    /// The name of the kind.
    #[serde(rename = "do")]
    pub what: String,
    /// It goes on only as long as the next one does, and they begin together.
    #[serde(default, skip_serializing_if = "is_default")]
    pub with_next: bool,
    /// What is set to something else than usual. A text can be the name of a value for everything
    /// that is a number or a target.
    #[serde(flatten)]
    pub set: BTreeMap<String, Set>,
}

/// What something of a task is set to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Set {
    /// On or off.
    Switch(bool),
    /// A number.
    Number(f32),
    /// Three numbers, such as a way.
    Vector([f32; 3]),
    /// A text, or the name of a value.
    Text(String),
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
        Self::Fixed(0.0)
    }
}

/// A part of how much a state matters: 0 where the value is `from`, and 1 where it is `to`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Score {
    /// What is looked at.
    pub of: Much,
    /// Here it does not matter at all.
    #[serde(skip_serializing_if = "is_default")]
    pub from: f32,
    /// Here it matters most.
    pub to: f32,
}

impl Default for Score {
    fn default() -> Self {
        Self {
            of: Much::Fixed(0.5),
            from: 0.0,
            to: 1.0,
        }
    }
}

/// A way from one state to another.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Way {
    /// The states in which it begins, or none for all of them.
    #[serde(skip_serializing_if = "is_default")]
    pub from: Vec<String>,
    /// The state to which it leads.
    #[serde(skip_serializing_if = "is_default")]
    pub to: String,
    /// It leads back to the state in which it was before. `to` counts if there is none.
    #[serde(skip_serializing_if = "is_default")]
    pub back: bool,
    /// All of these have to be so. Without any it is gone when the state is over.
    #[serde(skip_serializing_if = "is_default")]
    pub when: Vec<Test>,
}

/// Something that has to be so. The names are those of values, or of [`Fact`](super::Fact)s.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Test {
    /// It is greater.
    Above(String, Much),
    /// It is less.
    Below(String, Much),
    /// It is not 0, or there is one.
    On(String),
    /// It is 0, or there is none.
    Off(String),
    /// It was fired, see [`Brain::fire`](super::Brain::fire).
    Fired(String),
    /// At least one of these is so.
    Any(Vec<Test>),
    /// All of these are so. That is only of use inside of [`Any`](Self::Any).
    All(Vec<Test>),
    /// None of these is so.
    None(Vec<Test>),
}

/// Why a behaviour could not be used.
#[derive(Debug)]
pub enum MindError {
    /// The file cannot be read.
    Read(String, std::io::Error),
    /// The file is no behaviour.
    Text(serde_json::Error),
    /// It names something that is not there: what it is, the name, and where.
    Unknown(&'static str, String, String),
    /// It cannot be done: what is wrong, and where.
    Wrong(&'static str, String),
}

impl MindError {
    /// The state in which the mistake is, or the one that a way leads to.
    pub fn state(&self) -> Option<&str> {
        match self {
            Self::Unknown(.., state) | Self::Wrong(_, state) if !state.is_empty() => Some(state),
            _ => None,
        }
    }
}

impl fmt::Display for MindError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = self.state().map_or(String::new(), |s| format!("{s}: "));
        match self {
            Self::Read(file, e) => write!(f, "could not read {file}: {e}"),
            Self::Text(e) => write!(f, "the behaviour has a mistake: {e}"),
            Self::Unknown(what, name, _) => write!(f, "{place}there is no {what} \"{name}\""),
            Self::Wrong(why, _) => write!(f, "{place}{why}"),
        }
    }
}

impl std::error::Error for MindError {}

impl Behaviour {
    /// Reads a `.abehaviour` file.
    ///
    /// # Errors
    ///
    /// If it cannot be read or is no behaviour.
    pub fn read(path: impl AsRef<Path>) -> Result<Self, MindError> {
        let path = path.as_ref();
        let text = std::fs::read_to_string(path);
        Self::from_text(&text.map_err(|e| MindError::Read(path.display().to_string(), e))?)
    }

    /// The behaviour in a text.
    ///
    /// # Errors
    ///
    /// If it is none.
    pub fn from_text(text: &str) -> Result<Self, MindError> {
        serde_json::from_str(text).map_err(MindError::Text)
    }

    /// The text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).expect("a behaviour can be written")
    }

    /// The state with a name.
    pub fn state(&self, name: &str) -> Option<&State> {
        self.states.iter().find(|s| s.name == name)
    }

    /// Puts the states of other files into those that name them. Their names begin with the name
    /// of that state, such as `Fight/Chase`, and values with the same name are the same.
    ///
    /// # Errors
    ///
    /// If a file cannot be read, or if one is inside of itself.
    pub fn whole(self, load: &dyn Fn(&str) -> Result<Self, MindError>) -> Result<Self, MindError> {
        self.whole_below(load, &mut Vec::new())
    }

    fn whole_below(
        mut self,
        load: &dyn Fn(&str) -> Result<Self, MindError>,
        open: &mut Vec<String>,
    ) -> Result<Self, MindError> {
        for i in 0..self.states.len() {
            let file = std::mem::take(&mut self.states[i].file);
            if file.is_empty() {
                continue;
            }
            let outer = self.states[i].name.clone();
            if open.contains(&file) {
                return Err(MindError::Wrong("a file is inside of itself", outer));
            }
            open.push(file.clone());
            let inner = load(&file)?.whole_below(load, open)?;
            open.pop();
            let long = |name: String| format!("{outer}/{name}");
            self.states[i].begins = inner.begins;
            for value in inner.values {
                if self.values.iter().all(|v| v.name != value.name) {
                    self.values.push(value);
                }
            }
            self.states
                .extend(inner.states.into_iter().map(|state| State {
                    inside: if state.inside.is_empty() {
                        outer.clone()
                    } else {
                        long(state.inside)
                    },
                    name: long(state.name),
                    ..state
                }));
            self.ways.extend(inner.ways.into_iter().map(|way| Way {
                // One for every state is one for all of that file.
                from: if way.from.is_empty() {
                    vec![outer.clone()]
                } else {
                    way.from.into_iter().map(long).collect()
                },
                to: if way.to.is_empty() {
                    way.to
                } else {
                    long(way.to)
                },
                ..way
            }));
        }
        Ok(self)
    }
}
