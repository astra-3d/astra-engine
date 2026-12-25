//! A graph that is ready to run for a model: names are numbers, and states inside of others lie
//! beside each other in one list.

use std::ops::Range;
use std::sync::Arc;

use astra_engine::prelude::*;

use crate::choice::Choice;
use crate::graph::{
    Auto, Does, Graph, GraphError, Layer, MOST_MIXED, Machine, Much, State, Test, Way,
};
use crate::{Key, Motions, Spot};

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

#[derive(Clone, Debug)]
pub(crate) enum Check {
    Above(usize, f32),
    Below(usize, f32),
    On(usize),
    Off(usize),
    Fired(usize),
    For(f32),
    In(Range<usize>),
    /// The bit of a window.
    During(u64),
    Any(Vec<Check>),
    All(Vec<Check>),
    Not(Box<Check>),
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyState {
    /// With the names of the states that it is inside of: `Air/Land`.
    pub name: String,
    pub mix: Mix,
    pub speed: Number,
    pub once: bool,
    pub fits: bool,
    pub travels: bool,
    pub mirrored: bool,
    /// The ways that begin here, in the order in which they are asked.
    pub ways: Vec<usize>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyWay {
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
    /// How much it counts for each of its joints, if that is not the same.
    pub shares: Option<Vec<f32>>,
    /// The pose from which added movements differ.
    pub from: Option<Vec<Spot>>,
    /// Those without states inside.
    pub states: Vec<ReadyState>,
    pub ways: Vec<ReadyWay>,
    /// The state in the beginning.
    pub first: usize,
}

/// A moment of a movement.
#[derive(Clone, Debug)]
pub(crate) struct ReadyMoment {
    pub motion: usize,
    pub at: f32,
    /// Where it ends, and its bit, if it goes on for a while.
    pub window: Option<(f32, u64)>,
    pub name: Arc<str>,
}

/// What a value is in the course of a movement.
#[derive(Clone, Debug)]
pub(crate) struct ReadyCourse {
    pub motion: usize,
    pub value: usize,
    pub keys: Vec<Key<f32>>,
}

/// A graph that fits to the movements of a model. Many characters share one.
#[derive(Clone, Debug)]
pub struct Plan {
    pub(crate) motions: Arc<Motions>,
    /// Those of [`Auto::ALL`] are the first ones.
    pub(crate) values: Vec<(String, f32)>,
    pub(crate) layers: Vec<ReadyLayer>,
    /// By movement, and then by place.
    pub(crate) events: Vec<ReadyMoment>,
    /// The names of moments that go on for a while. Their bits are in this order.
    pub(crate) windows: Vec<Arc<str>>,
    /// By movement.
    pub(crate) courses: Vec<ReadyCourse>,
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
        let mut windows: Vec<Arc<str>> = Vec::new();
        for event in graph.events.iter().filter(|e| e.until.is_some()) {
            if windows.iter().all(|w| **w != *event.name) {
                windows.push(Arc::from(event.name.as_str()));
            }
        }
        if windows.len() > 64 {
            return Err(GraphError::Wrong(
                "more than 64 names of moments go on for a while",
            ));
        }
        let names = Names {
            values: &values,
            motions: &motions,
            windows: &windows,
        };
        let layers = graph.layers.iter().map(|layer| names.layer(layer));
        let layers = layers.collect::<Result<Vec<_>, _>>()?;
        if layers.is_empty() {
            return Err(GraphError::Wrong("it has no layer"));
        }
        let events = graph.events.iter().map(|event| {
            let at = if event.at.is_finite() { event.at } else { 0.0 };
            // One at the very beginning comes just after it, or it would be over already.
            let at = at.clamp(1e-4, 1.0);
            let until = event.until.filter(|u| u.is_finite());
            Ok(ReadyMoment {
                motion: names.motion(&event.motion)?,
                at,
                window: until
                    .map(|until| Ok((until.clamp(at, 1.0), names.window(&event.name)?)))
                    .transpose()?,
                name: Arc::from(event.name.as_str()),
            })
        });
        let mut events = events.collect::<Result<Vec<_>, GraphError>>()?;
        events.sort_by(|a, b| a.motion.cmp(&b.motion).then(a.at.total_cmp(&b.at)));
        let courses = graph.curves.iter().map(|course| {
            let value = names.value(&course.value)?;
            if value < Auto::ALL.len() {
                return Err(GraphError::Wrong(
                    "a curve sets a value that comes from how it goes",
                ));
            }
            let mut keys = course.keys.clone();
            keys.retain(|k| k.at.is_finite() && k.to.is_finite());
            keys.sort_by(|a, b| a.at.total_cmp(&b.at));
            Ok(ReadyCourse {
                motion: names.motion(&course.motion)?,
                value,
                keys,
            })
        });
        let mut courses = courses.collect::<Result<Vec<_>, GraphError>>()?;
        courses.sort_by_key(|c| c.motion);
        Ok(Self {
            motions,
            values,
            layers,
            events,
            windows,
            courses,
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
            windows: Vec::new(),
            courses: Vec::new(),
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

    /// The moments of a movement.
    pub(crate) fn moments(&self, motion: usize) -> impl Iterator<Item = &ReadyMoment> {
        let first = self.events.partition_point(|e| e.motion < motion);
        self.events[first..]
            .iter()
            .take_while(move |e| e.motion == motion)
    }

    pub(crate) fn value(&self, name: &str) -> Option<usize> {
        self.values.iter().position(|(n, _)| n == name)
    }
}

struct Names<'a> {
    values: &'a [(String, f32)],
    motions: &'a Motions,
    windows: &'a [Arc<str>],
}

/// A state of a graph among those that are laid beside each other.
enum Node {
    State(usize),
    Junction(usize),
    /// Where it begins, and all states inside.
    Inside(Entry, Range<usize>),
}

/// Where a way leads.
#[derive(Clone)]
struct Entry {
    to: Goal,
    /// A way from everywhere does not begin in these.
    all: Range<usize>,
}

#[derive(Clone, Copy)]
enum Goal {
    State(usize),
    Junction(usize),
}

impl Node {
    fn entry(&self) -> Entry {
        match self {
            Self::State(state) => Entry {
                to: Goal::State(*state),
                all: *state..state + 1,
            },
            Self::Junction(junction) => Entry {
                to: Goal::Junction(*junction),
                all: 0..0,
            },
            Self::Inside(first, all) => Entry {
                to: first.to,
                all: all.clone(),
            },
        }
    }
}

/// A way before junctions are taken out.
#[derive(Clone)]
struct Open {
    from: Vec<usize>,
    /// It begins in every state of its machine.
    is_every: bool,
    to: Entry,
    way: ReadyWay,
    /// Those further outside are asked first.
    depth: usize,
}

/// The states and ways of a layer, all beside each other.
#[derive(Default)]
struct Flat {
    states: Vec<ReadyState>,
    ways: Vec<Open>,
    /// The ways that begin in each junction.
    junctions: Vec<Vec<Open>>,
}

/// Ways through junctions would become too many.
const MOST_WAYS: usize = 4096;

impl Flat {
    /// Goes from a junction on to all states to which it leads.
    fn follow(&self, open: &Open, seen: &mut Vec<usize>, found: &mut Vec<Open>) {
        let junction = match open.to.to {
            Goal::State(_) => {
                found.push(open.clone());
                return;
            }
            Goal::Junction(junction) => junction,
        };
        if seen.contains(&junction) || found.len() > MOST_WAYS {
            return;
        }
        seen.push(junction);
        for next in &self.junctions[junction] {
            let when = open.way.when.iter().chain(&next.way.when).cloned();
            let way = ReadyWay {
                when: when.collect(),
                after: match (open.way.after, next.way.after) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    (a, b) => a.or(b),
                },
                ..next.way.clone()
            };
            // Where the junction is does not matter, but what is around its goal does.
            let to = Entry {
                to: next.to.to,
                all: next.to.all.clone(),
            };
            let own = Open {
                to,
                way,
                ..open.clone()
            };
            self.follow(&own, seen, found);
        }
        seen.pop();
    }

    fn finish(
        mut self,
        first: Goal,
    ) -> Result<(Vec<ReadyState>, Vec<ReadyWay>, usize), GraphError> {
        self.ways.sort_by_key(|w| w.depth);
        let mut found = Vec::new();
        for way in &self.ways {
            self.follow(way, &mut Vec::new(), &mut found);
        }
        if found.len() > MOST_WAYS {
            return Err(GraphError::Wrong("too many ways go through its junctions"));
        }
        let first = match first {
            Goal::State(state) => state,
            // It begins where the first way leads.
            goal @ Goal::Junction(_) => {
                let open = Open {
                    from: Vec::new(),
                    is_every: false,
                    to: Entry {
                        to: goal,
                        all: 0..0,
                    },
                    way: ReadyWay {
                        to: 0,
                        when: Vec::new(),
                        after: None,
                        fade: 0.0,
                    },
                    depth: 0,
                };
                let mut ends = Vec::new();
                self.follow(&open, &mut Vec::new(), &mut ends);
                let end = ends.iter().find_map(|open| match open.to.to {
                    Goal::State(state) => Some(state),
                    Goal::Junction(_) => None,
                });
                end.ok_or(GraphError::Wrong("no way leads out of its first junction"))?
            }
        };
        let mut ways = Vec::with_capacity(found.len());
        for open in found {
            let Goal::State(to) = open.to.to else {
                continue;
            };
            for state in open.from {
                if !(open.is_every && open.to.all.contains(&state)) {
                    self.states[state].ways.push(ways.len());
                }
            }
            ways.push(ReadyWay { to, ..open.way });
        }
        Ok((self.states, ways, first))
    }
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
            Does::Nothing | Does::Inside(_) | Does::Junction => Mix::Nothing,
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

    fn window(&self, name: &str) -> Result<u64, GraphError> {
        let found = self.windows.iter().position(|w| **w == *name);
        let found = found
            .ok_or_else(|| GraphError::Unknown("moment that goes on for a while", name.to_owned()));
        Ok(1 << found?)
    }

    /// `within` finds the states with a name inside of those where the way begins.
    fn check(
        &self,
        test: &Test,
        within: &dyn Fn(&str) -> Option<Range<usize>>,
    ) -> Result<Check, GraphError> {
        let all = |tests: &[Test]| {
            let all = tests.iter().map(|test| self.check(test, within));
            all.collect::<Result<Vec<_>, _>>()
        };
        Ok(match test {
            Test::Above(name, than) => Check::Above(self.value(name)?, *than),
            Test::Below(name, than) => Check::Below(self.value(name)?, *than),
            Test::On(name) => Check::On(self.value(name)?),
            Test::Off(name) => Check::Off(self.value(name)?),
            Test::Fired(name) => Check::Fired(self.value(name)?),
            Test::For(seconds) => Check::For(*seconds),
            Test::In(name) => {
                let found = within(name);
                Check::In(found.ok_or_else(|| {
                    GraphError::Unknown("state inside of another one", name.clone())
                })?)
            }
            Test::During(name) => Check::During(self.window(name)?),
            Test::Any(tests) => Check::Any(all(tests)?),
            Test::All(tests) => Check::All(all(tests)?),
            Test::Not(test) => Check::Not(Box::new(self.check(test, within)?)),
        })
    }

    fn state(&self, state: &State, path: &str) -> Result<ReadyState, GraphError> {
        Ok(ReadyState {
            name: format!("{path}{}", state.name),
            mix: self.mix(&state.does)?,
            speed: self.number(&state.speed)?,
            once: state.once,
            fits: state.fits,
            travels: state.travels,
            mirrored: state.mirrored,
            ways: Vec::new(),
        })
    }

    /// Lays the states of a machine beside those that are there, and says where it begins.
    fn machine(
        &self,
        machine: &Machine,
        path: &str,
        depth: usize,
        flat: &mut Flat,
    ) -> Result<Entry, GraphError> {
        if depth > 16 {
            return Err(GraphError::Wrong(
                "its states are too deep inside of others",
            ));
        }
        let first = flat.states.len();
        let mut nodes = Vec::with_capacity(machine.states.len());
        for (i, state) in machine.states.iter().enumerate() {
            if machine.states[..i].iter().any(|s| s.name == state.name) {
                return Err(GraphError::Wrong("two states have the same name"));
            }
            nodes.push(match &state.does {
                Does::Inside(inner) => {
                    let path = format!("{path}{}/", state.name);
                    let begin = flat.states.len();
                    let entry = self.machine(inner, &path, depth + 1, flat)?;
                    Node::Inside(entry, begin..flat.states.len())
                }
                Does::Junction => {
                    flat.junctions.push(Vec::new());
                    Node::Junction(flat.junctions.len() - 1)
                }
                _ => {
                    flat.states.push(self.state(state, path)?);
                    Node::State(flat.states.len() - 1)
                }
            });
        }
        let all = first..flat.states.len();
        let find = |name: &str| {
            let found = machine.states.iter().position(|s| s.name == *name);
            found.ok_or_else(|| GraphError::Unknown("state", name.to_owned()))
        };
        let node = |name: &String| find(name).map(|i| &nodes[i]);
        for way in &machine.ways {
            self.way(way, path, depth, &all, &node, flat)?;
        }
        let entry = nodes.first().map(Node::entry);
        entry.ok_or(GraphError::Wrong(if depth == 0 {
            "a layer has no state"
        } else {
            "nothing is inside of a state that has states of its own"
        }))
    }

    fn way<'n>(
        &self,
        way: &Way,
        path: &str,
        depth: usize,
        all: &Range<usize>,
        node: &dyn Fn(&String) -> Result<&'n Node, GraphError>,
        flat: &mut Flat,
    ) -> Result<(), GraphError> {
        // Inside of the first beginning that has a state with this name. A way that begins in a
        // junction does not know which one it is, so then it is the first one of all.
        let within = |states: &[ReadyState], name: &str| -> Option<Range<usize>> {
            let find = |place: &str| {
                let is_in = |s: &ReadyState| is_within(&s.name, place);
                let first = states.iter().position(is_in)?;
                let count = states[first..].iter().take_while(|s| is_in(s)).count();
                Some(first..first + count)
            };
            let places = way.from.iter().map(|from| format!("{path}{from}/{name}"));
            let mut places = places.chain([format!("{path}{name}")]);
            places.find_map(|place| find(&place)).or_else(|| {
                let inner = format!("/{name}");
                let own = states.iter().filter(|s| s.name.starts_with(path));
                let mut own = own.filter_map(|s| {
                    let end = s.name.find(&inner)? + inner.len();
                    let place = &s.name[..end];
                    is_within(&s.name, place).then_some(place)
                });
                find(own.next()?)
            })
        };
        let when = way.when.iter();
        let when = when.map(|test| self.check(test, &|name| within(&flat.states, name)));
        let mut open = Open {
            from: Vec::new(),
            is_every: way.from.is_empty(),
            to: node(&way.to)?.entry(),
            way: ReadyWay {
                to: 0,
                when: when.collect::<Result<_, _>>()?,
                after: way.after,
                fade: if way.fade.is_finite() {
                    way.fade.max(0.0)
                } else {
                    0.0
                },
            },
            depth,
        };
        if way.from.is_empty() {
            open.from.extend(all.clone());
        }
        for from in &way.from {
            match node(from)? {
                Node::State(state) => open.from.push(*state),
                Node::Inside(_, all) => open.from.extend(all.clone()),
                Node::Junction(junction) => flat.junctions[*junction].push(open.clone()),
            }
        }
        if !open.from.is_empty() {
            flat.ways.push(open);
        }
        Ok(())
    }

    fn layer(&self, layer: &Layer) -> Result<ReadyLayer, GraphError> {
        let below = |name: &String| {
            let found = self.motions.below(name);
            found.ok_or_else(|| GraphError::Unknown("joint", name.clone()))
        };
        let joints = if layer.joint.is_empty() {
            0..self.motions.joints.len()
        } else {
            below(&layer.joint)?
        };
        let mut shares = vec![1.0; joints.len()];
        for (joint, share) in &layer.shares {
            for joint in below(joint)?.filter(|j| joints.contains(j)) {
                shares[joint - joints.start] = share.clamp(0.0, 1.0);
            }
        }
        let shares = shares.iter().any(|s| *s != 1.0).then_some(shares);
        let from = if layer.added_to.is_empty() {
            None
        } else {
            let mut spots = Vec::new();
            let motion = self.motion(&layer.added_to)?;
            self.motions.sample(motion, 0.0, &mut spots);
            Some(spots)
        };
        let mut flat = Flat::default();
        let first = self.machine(&layer.machine, "", 0, &mut flat)?;
        let chooses = |s: &ReadyState| matches!(s.mix, Mix::Choose(_));
        if joints.len() < self.motions.joints.len() && flat.states.iter().any(chooses) {
            return Err(GraphError::Wrong(
                "only a layer for the whole body can choose its movements",
            ));
        }
        let (states, ways, first) = flat.finish(first.to)?;
        Ok(ReadyLayer {
            joints,
            much: self.number(&layer.much)?,
            shares,
            from,
            ways,
            states,
            first,
        })
    }
}

/// Whether a state is another one, or inside of it: `Air/Land` is within `Air`.
pub(crate) fn is_within(state: &str, other: &str) -> bool {
    let rest = state.strip_prefix(other);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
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
