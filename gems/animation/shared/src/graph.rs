//! What a character does when: states, ways between them, and layers for parts of its body.

use std::fmt;
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::choice::Choice;
use crate::{Motions, Spot};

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

/// States of which one is on at a time, for the body or a part of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Layer {
    /// The joint that it moves, with all below it. The whole body if it is empty.
    #[serde(skip_serializing_if = "is_default")]
    pub joint: String,
    /// How much it counts, from 0 to 1.
    #[serde(skip_serializing_if = "is_default")]
    pub much: Much,
    /// If it is not empty, movements are added to what is there, as far as they differ from the
    /// beginning of this one. That is good for aiming, breathing and being hit.
    #[serde(skip_serializing_if = "is_default")]
    pub added_to: String,
    /// The first one is on in the beginning.
    pub states: Vec<State>,
    /// The first one in the list that can be gone is taken.
    #[serde(skip_serializing_if = "is_default")]
    pub ways: Vec<Way>,
    /// Where an editor shows the ways that begin in every state.
    #[serde(skip_serializing_if = "is_default")]
    pub at: Option<[f32; 2]>,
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
}

/// A place in a movement with a name, such as where a foot comes down.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Moment {
    /// The movement.
    pub motion: String,
    /// How much of it is done then, from 0 to 1.
    pub at: f32,
    /// What scripts hear.
    pub name: String,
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

/// A number, or the place of a value.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Number {
    Fixed(f32),
    Value(usize),
}

impl Number {
    pub fn get(self, values: &[f32]) -> f32 {
        match self {
            Self::Fixed(number) => number,
            Self::Value(place) => values[place],
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum Mix {
    Nothing,
    One(usize),
    Line(usize, Vec<(f32, usize)>),
    Plane([usize; 2], Vec<(Vec2, usize)>),
    Choose(Arc<Choice>),
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum Check {
    Above(usize, f32),
    Below(usize, f32),
    On(usize),
    Off(usize),
    Fired(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyState {
    pub name: String,
    pub mix: Mix,
    pub speed: Number,
    pub once: bool,
    pub fits: bool,
    pub travels: bool,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyWay {
    /// None for all.
    pub from: Option<Vec<usize>>,
    pub to: usize,
    pub when: Vec<Check>,
    pub after: Option<f32>,
    pub fade: f32,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyLayer {
    /// The joints that it moves.
    pub joints: Range<usize>,
    pub much: Number,
    /// The pose from which added movements differ.
    pub from: Option<Vec<Spot>>,
    pub states: Vec<ReadyState>,
    pub ways: Vec<ReadyWay>,
}

/// A graph that fits to the movements of a model. Many characters share one.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(crate) motions: Arc<Motions>,
    /// Those of [`Auto::ALL`] are the first ones.
    pub(crate) values: Vec<(String, f32)>,
    pub(crate) layers: Vec<ReadyLayer>,
    /// By movement, and then by place.
    pub(crate) events: Vec<(usize, f32, Arc<str>)>,
}

impl Plan {
    /// Finds everything that a graph names.
    ///
    /// # Errors
    ///
    /// If something is not there, or the graph makes no sense.
    pub fn new(graph: &Graph, motions: Arc<Motions>) -> Result<Self, GraphError> {
        if motions.joints.is_empty() {
            return Err(GraphError::Wrong("the model has no skeleton"));
        }
        let autos = Auto::ALL.map(|auto| (auto.name().to_owned(), 0.0));
        let mut values: Vec<(String, f32)> = autos.into();
        for value in &graph.values {
            if values.iter().any(|(name, _)| *name == value.name) {
                return Err(GraphError::Wrong("two values have the same name"));
            }
            values.push((value.name.clone(), value.first));
        }
        if values.len() > 64 {
            return Err(GraphError::Wrong("it has more than 59 values"));
        }
        let names = Names {
            values: &values,
            motions: &motions,
        };
        let layers = graph.layers.iter().map(|layer| names.layer(layer));
        let layers = layers.collect::<Result<Vec<_>, _>>()?;
        if layers.is_empty() {
            return Err(GraphError::Wrong("it has no layer"));
        }
        let events = graph.events.iter().map(|event| {
            let at = if event.at.is_finite() { event.at } else { 0.0 };
            let name = Arc::from(event.name.as_str());
            // One at the very beginning comes just after it, or it would be over already.
            Ok((names.motion(&event.motion)?, at.clamp(1e-4, 1.0), name))
        });
        let mut events = events.collect::<Result<Vec<_>, GraphError>>()?;
        events.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        Ok(Self {
            motions,
            values,
            layers,
            events,
        })
    }

    /// One without layers.
    pub(crate) fn empty(motions: Arc<Motions>) -> Self {
        let autos = Auto::ALL.map(|auto| (auto.name().to_owned(), 0.0));
        Self {
            motions,
            values: autos.into(),
            layers: Vec::new(),
            events: Vec::new(),
        }
    }

    /// Whether it has no layers, as that of [`Figure::over`](crate::Figure::over).
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// The skeleton and the movements.
    pub fn motions(&self) -> &Arc<Motions> {
        &self.motions
    }

    /// The names of all values, those of [`Auto`] first.
    pub fn value_names(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|(name, _)| name.as_str())
    }

    pub(crate) fn value(&self, name: &str) -> Option<usize> {
        self.values.iter().position(|(n, _)| n == name)
    }
}

struct Names<'a> {
    values: &'a [(String, f32)],
    motions: &'a Motions,
}

impl Names<'_> {
    fn value(&self, name: &str) -> Result<usize, GraphError> {
        let found = self.values.iter().position(|(n, _)| n == name);
        found.ok_or_else(|| GraphError::Unknown("value", name.into()))
    }

    fn motion(&self, name: &str) -> Result<usize, GraphError> {
        let found = self.motions.find(name);
        found.ok_or_else(|| GraphError::Unknown("movement", name.into()))
    }

    fn number(&self, much: &Much) -> Result<Number, GraphError> {
        Ok(match much {
            Much::Fixed(number) => Number::Fixed(*number),
            Much::Value(name) => Number::Value(self.value(name)?),
        })
    }

    fn mix(&self, does: &Does) -> Result<Mix, GraphError> {
        let count = match does {
            Does::Line { motions, .. } => motions.len(),
            Does::Plane { motions, .. } => motions.len(),
            // As many as there are.
            Does::Choose { motions } => motions.len().min(1),
            _ => 1,
        };
        if !(1..=MOST_MIXED).contains(&count) {
            return Err(GraphError::Wrong(
                "a state mixes no movement, or more than 12",
            ));
        }
        Ok(match does {
            Does::Nothing => Mix::Nothing,
            Does::Motion(name) => Mix::One(self.motion(name)?),
            Does::Line { by, motions } => {
                let all = motions
                    .iter()
                    .map(|(at, name)| Ok((*at, self.motion(name)?)));
                let mut all = all.collect::<Result<Vec<_>, GraphError>>()?;
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                Mix::Line(self.value(by)?, all)
            }
            Does::Plane { by, motions } => {
                let all = motions.iter();
                let all = all.map(|(at, name)| Ok((Vec2::from(*at), self.motion(name)?)));
                let all = all.collect::<Result<Vec<_>, GraphError>>()?;
                Mix::Plane([self.value(&by[0])?, self.value(&by[1])?], all)
            }
            Does::Choose { motions } => {
                let all = motions.iter().map(|name| self.motion(name));
                let mut all = all.collect::<Result<Vec<_>, _>>()?;
                all.sort_unstable();
                all.dedup();
                let choice = Choice::new(self.motions, &all);
                Mix::Choose(Arc::new(choice.ok_or(GraphError::Wrong(
                    "only a body with two legs can choose its movements",
                ))?))
            }
        })
    }

    fn check(&self, test: &Test) -> Result<Check, GraphError> {
        Ok(match test {
            Test::Above(name, than) => Check::Above(self.value(name)?, *than),
            Test::Below(name, than) => Check::Below(self.value(name)?, *than),
            Test::On(name) => Check::On(self.value(name)?),
            Test::Off(name) => Check::Off(self.value(name)?),
            Test::Fired(name) => Check::Fired(self.value(name)?),
        })
    }

    fn layer(&self, layer: &Layer) -> Result<ReadyLayer, GraphError> {
        let joints = if layer.joint.is_empty() {
            0..self.motions.joints.len()
        } else {
            let found = self.motions.below(&layer.joint);
            found.ok_or_else(|| GraphError::Unknown("joint", layer.joint.clone()))?
        };
        let from = if layer.added_to.is_empty() {
            None
        } else {
            let mut spots = Vec::new();
            let motion = self.motion(&layer.added_to)?;
            self.motions.sample(motion, 0.0, &mut spots);
            Some(spots)
        };
        let state = |name: &String| {
            let found = layer.states.iter().position(|s| s.name == *name);
            found.ok_or_else(|| GraphError::Unknown("state", name.clone()))
        };
        let states = layer.states.iter().map(|state| {
            Ok(ReadyState {
                name: state.name.clone(),
                mix: self.mix(&state.does)?,
                speed: self.number(&state.speed)?,
                once: state.once,
                fits: state.fits,
                travels: state.travels,
            })
        });
        let states = states.collect::<Result<Vec<_>, GraphError>>()?;
        let chooses = |s: &ReadyState| matches!(s.mix, Mix::Choose(_));
        if joints.len() < self.motions.joints.len() && states.iter().any(chooses) {
            return Err(GraphError::Wrong(
                "only a layer for the whole body can choose its movements",
            ));
        }
        if states.is_empty() {
            return Err(GraphError::Wrong("a layer has no state"));
        }
        let ways = layer.ways.iter().map(|way| {
            let from = way.from.iter().map(state).collect::<Result<Vec<_>, _>>()?;
            let when = way.when.iter().map(|test| self.check(test));
            Ok(ReadyWay {
                from: (!from.is_empty()).then_some(from),
                to: state(&way.to)?,
                when: when.collect::<Result<_, _>>()?,
                after: way.after,
                fade: if way.fade.is_finite() {
                    way.fade.max(0.0)
                } else {
                    0.0
                },
            })
        });
        Ok(ReadyLayer {
            joints,
            much: self.number(&layer.much)?,
            from,
            ways: ways.collect::<Result<_, GraphError>>()?,
            states,
        })
    }
}

/// How much each of some movements counts. Together they are 1.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Shares {
    all: [(usize, f32); MOST_MIXED],
    count: usize,
}

impl Shares {
    pub fn one(motion: usize) -> Self {
        let mut shares = Self::default();
        shares.push(motion, 1.0);
        shares
    }

    fn push(&mut self, motion: usize, share: f32) {
        // What nobody would see only costs time.
        if share > 0.004 && self.count < MOST_MIXED {
            self.all[self.count] = (motion, share);
            self.count += 1;
        }
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.all[..self.count].iter().copied()
    }

    /// The one that counts most.
    pub fn most(&self) -> Option<usize> {
        let most = self.iter().max_by(|a, b| a.1.total_cmp(&b.1));
        most.map(|(motion, _)| motion)
    }

    /// Adds up something of each movement.
    pub fn sum(&self, of: impl Fn(usize) -> f32) -> f32 {
        self.iter().map(|(motion, share)| of(motion) * share).sum()
    }

    fn even(mut self) -> Self {
        let whole = self.sum(|_| 1.0).max(1e-6);
        self.all[..self.count].iter_mut().for_each(|s| s.1 /= whole);
        self
    }
}

impl Mix {
    pub fn shares(&self, values: &[f32]) -> Shares {
        let mut shares = Shares::default();
        match self {
            // What is chosen is known to who does it.
            Self::Nothing | Self::Choose(_) => {}
            Self::One(motion) => return Shares::one(*motion),
            Self::Line(by, all) => {
                let at = values[*by];
                let next = all.partition_point(|(place, _)| *place <= at);
                if next == 0 || next == all.len() {
                    return Shares::one(all[next.saturating_sub(1)].1);
                }
                let (a, b) = (all[next - 1], all[next]);
                let part = (at - a.0) / (b.0 - a.0);
                shares.push(a.1, 1.0 - part);
                shares.push(b.1, part);
            }
            Self::Plane(by, all) => {
                let at = Vec2::new(values[by[0]], values[by[1]]);
                // Each one counts up to the line on which the nearest other one is alone.
                for (i, (place, motion)) in all.iter().enumerate() {
                    let others = all.iter().enumerate().filter(|(k, _)| *k != i);
                    let part = others.map(|(_, (other, _))| {
                        let way = *other - *place;
                        1.0 - (at - *place).dot(way) / way.length_squared().max(1e-9)
                    });
                    shares.push(*motion, part.fold(1.0, f32::min).max(0.0));
                }
                if shares.count == 0 {
                    return Shares::one(all[0].1);
                }
            }
        }
        shares.even()
    }
}
