//! A behaviour whose names have been found, so that thousands can follow it.

use std::collections::HashMap;
use std::sync::Arc;

use astra_engine::prelude::Vec3;

use super::file::{Begins, Behaviour, DEEPEST, MindError, Much, Own, Set, Test, Whose};
use super::kinds::{Abilities, Fact, MOST_SETTINGS, Taken, Takes, TaskKind, Thing};

/// What a behaviour knows about itself. These names are asked like those of
/// [`Fact`](super::Fact)s: each with whether it is a target, and what it is.
pub const INNER: &[(&str, bool, &str)] = &[
    ("seconds", false, "How long it has been in this state."),
    ("over", false, "All that this state does is over."),
    ("done", false, "All that this state does is done."),
    (
        "failed",
        false,
        "Something that this state does was not possible.",
    ),
    ("home", true, "The place where it was in the beginning."),
    (
        "who",
        true,
        "Who was behind what happened last, such as whoever touched it.",
    ),
];

/// What is read while it runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Read {
    Fixed(f32),
    Own(u16),
    Fact(u16),
    Seconds,
    Over,
    Done,
    Failed,
    Home,
    Who,
    /// A setting that is left empty.
    Nothing,
}

#[derive(Clone, Debug)]
pub(crate) enum Check {
    Above(Read, Read),
    Below(Read, Read),
    On(Read),
    Off(Read),
    Fired(u8),
    Any(Vec<Check>),
    All(Vec<Check>),
    None(Vec<Check>),
}

/// What a setting is, or where it is read.
#[derive(Clone, Debug)]
pub(crate) enum Set2 {
    Fixed(Taken),
    Number(Read, f32, f32),
    Target(Read),
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyTask {
    pub kind: TaskKind,
    pub with_next: bool,
    pub set: Vec<Set2>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyWay {
    /// Its number in the file, for whoever watches.
    pub number: u16,
    pub to: Option<u16>,
    pub back: bool,
    pub when: Vec<Check>,
}

#[derive(Clone, Debug)]
pub(crate) struct ReadyState {
    pub name: Arc<str>,
    pub outer: Option<u16>,
    pub depth: u8,
    pub inner: Vec<u16>,
    pub begins: Begins,
    pub does: Vec<ReadyTask>,
    pub again: bool,
    pub score: Vec<(Read, f32, f32)>,
    pub ways: Vec<ReadyWay>,
}

/// A behaviour that can be followed. All who do the same share one.
#[derive(Debug)]
pub struct Ready {
    pub(crate) values: Vec<Own>,
    pub(crate) drifts: Vec<u16>,
    /// Those that belong to a squad or to the world.
    pub(crate) shared: Vec<(u16, Whose, Arc<str>)>,
    pub(crate) states: Vec<ReadyState>,
    pub(crate) begins: Begins,
    pub(crate) outermost: Vec<u16>,
    pub(crate) every: Vec<ReadyWay>,
    pub(crate) events: Vec<Arc<str>>,
    pub(crate) facts: Vec<Fact>,
    /// Where each state came from, to go on in a changed one.
    pub(crate) by_name: HashMap<Arc<str>, u16>,
}

struct Names<'a> {
    values: &'a [Own],
    can: &'a Abilities,
    events: Vec<Arc<str>>,
    facts: Vec<Fact>,
}

impl Names<'_> {
    fn target(&mut self, name: &str, place: &str) -> Result<Read, MindError> {
        if name.is_empty() {
            return Ok(Read::Nothing);
        }
        self.read(name, place)
    }

    fn read(&mut self, name: &str, place: &str) -> Result<Read, MindError> {
        if let Some(own) = self.values.iter().position(|v| v.name == name) {
            return Ok(Read::Own(own as u16));
        }
        let inner = match name {
            "seconds" => Some(Read::Seconds),
            "over" => Some(Read::Over),
            "done" => Some(Read::Done),
            "failed" => Some(Read::Failed),
            "home" => Some(Read::Home),
            "who" => Some(Read::Who),
            _ => None,
        };
        if let Some(inner) = inner {
            return Ok(inner);
        }
        if let Some(known) = self.facts.iter().position(|f| f.name == name) {
            return Ok(Read::Fact(known as u16));
        }
        let Some(fact) = self.can.facts.iter().find(|f| f.name == name) else {
            return Err(MindError::Unknown("value", name.into(), place.into()));
        };
        self.facts.push(fact.clone());
        Ok(Read::Fact(self.facts.len() as u16 - 1))
    }

    fn much(&mut self, much: &Much, place: &str) -> Result<Read, MindError> {
        match much {
            Much::Fixed(number) => Ok(Read::Fixed(*number)),
            Much::Value(name) => self.read(name, place),
        }
    }

    fn event(&mut self, name: &str, place: &str) -> Result<u8, MindError> {
        let known = self.events.iter().position(|e| **e == *name);
        let at = known.unwrap_or_else(|| {
            self.events.push(name.into());
            self.events.len() - 1
        });
        if at >= 64 {
            return Err(MindError::Wrong(
                "it waits for more than 64 events",
                place.into(),
            ));
        }
        Ok(at as u8)
    }

    fn checks(&mut self, tests: &[Test], place: &str) -> Result<Vec<Check>, MindError> {
        tests.iter().map(|test| self.check(test, place)).collect()
    }

    fn check(&mut self, test: &Test, place: &str) -> Result<Check, MindError> {
        Ok(match test {
            Test::Above(name, than) => {
                Check::Above(self.read(name, place)?, self.much(than, place)?)
            }
            Test::Below(name, than) => {
                Check::Below(self.read(name, place)?, self.much(than, place)?)
            }
            Test::On(name) => Check::On(self.read(name, place)?),
            Test::Off(name) => Check::Off(self.read(name, place)?),
            Test::Fired(name) => Check::Fired(self.event(name, place)?),
            Test::Any(all) => Check::Any(self.checks(all, place)?),
            Test::All(all) => Check::All(self.checks(all, place)?),
            Test::None(all) => Check::None(self.checks(all, place)?),
        })
    }

    fn task(&mut self, task: &super::file::Task, place: &str) -> Result<ReadyTask, MindError> {
        let Some(kind) = self.can.task(&task.what).cloned() else {
            return Err(MindError::Unknown("task", task.what.clone(), place.into()));
        };
        if let Some(key) = (task.set.keys()).find(|k| kind.settings.iter().all(|s| s.key != **k)) {
            return Err(MindError::Unknown("setting", key.clone(), place.into()));
        }
        let mut set = Vec::with_capacity(MOST_SETTINGS);
        for setting in kind.settings {
            let own = task.set.get(setting.key);
            let wrong = || MindError::Wrong("a setting is of the wrong kind", place.into());
            let text = |text: &str| Set2::Fixed(Taken::Text(text.into()));
            set.push(match (setting.takes, own) {
                (Takes::Switch(on), None) | (Takes::Switch(_), Some(&Set::Switch(on))) => {
                    Set2::Fixed(Taken::Thing(on.into(), None))
                }
                (Takes::Number { usual, .. }, None) => {
                    Set2::Number(Read::Fixed(usual), f32::MIN, f32::MAX)
                }
                (Takes::Number { range, .. }, Some(Set::Number(number))) => Set2::Number(
                    Read::Fixed(number.clamp(range.0, range.1)),
                    range.0,
                    range.1,
                ),
                (Takes::Number { range, .. }, Some(Set::Text(name))) => {
                    Set2::Number(self.read(name, place)?, range.0, range.1)
                }
                (Takes::Vector(vector), None) | (Takes::Vector(_), Some(&Set::Vector(vector))) => {
                    Set2::Fixed(Taken::Vector(Vec3::from(vector)))
                }
                (Takes::Text(usual), None) => text(usual),
                (Takes::Choice(names), None) => text(names.first().copied().unwrap_or_default()),
                (Takes::File(_), None) => text(""),
                (Takes::Text(_) | Takes::File(_), Some(Set::Text(own))) => text(own),
                (Takes::Choice(names), Some(Set::Text(own))) if names.contains(&&**own) => {
                    text(own)
                }
                (Takes::Target(usual), None) => Set2::Target(self.target(usual, place)?),
                (Takes::Target(_), Some(Set::Text(name))) => {
                    Set2::Target(self.target(name, place)?)
                }
                (Takes::Value, Some(Set::Text(name))) => {
                    let found = self.values.iter().position(|v| v.name == *name);
                    let found = found
                        .ok_or_else(|| MindError::Unknown("value", name.clone(), place.into()))?;
                    Set2::Fixed(Taken::Own(found as u16))
                }
                (Takes::Value, None) => {
                    let why = "a task does not say which value it changes";
                    return Err(MindError::Wrong(why, place.into()));
                }
                _ => return Err(wrong()),
            });
        }
        Ok(ReadyTask {
            kind,
            with_next: task.with_next,
            set,
        })
    }
}

impl Ready {
    /// Finds everything that a behaviour names. Files inside of it have to be there already, see
    /// [`Behaviour::whole`].
    ///
    /// # Errors
    ///
    /// If something is not there, or it makes no sense.
    pub fn new(behaviour: &Behaviour, can: &Abilities) -> Result<Self, MindError> {
        let wrong = |why, place: &str| Err(MindError::Wrong(why, place.into()));
        let count = behaviour.states.len();
        if count == 0 {
            return wrong("it has no state", "");
        }
        if count > 4000 || behaviour.values.len() > 1000 {
            return wrong("it is too large", "");
        }
        for (i, value) in behaviour.values.iter().enumerate() {
            if behaviour.values[..i].iter().any(|v| v.name == value.name) {
                return Err(MindError::Wrong(
                    "two values have the same name",
                    String::new(),
                ));
            }
        }
        let mut by_name = HashMap::new();
        for (i, state) in behaviour.states.iter().enumerate() {
            let name: Arc<str> = state.name.as_str().into();
            if by_name.insert(name, i as u16).is_some() {
                return wrong("two states have this name", &state.name);
            }
            if !state.file.is_empty() {
                return wrong("its file was not read", &state.name);
            }
        }
        let find = |name: &str, place: &str| {
            let found = by_name.get(name).copied();
            found.ok_or_else(|| MindError::Unknown("state", name.into(), place.into()))
        };
        let mut names = Names {
            values: &behaviour.values,
            can,
            events: Vec::new(),
            facts: Vec::new(),
        };
        let mut states = Vec::with_capacity(count);
        for state in &behaviour.states {
            let place = &*state.name;
            let outer = match &*state.inside {
                "" => None,
                outer => Some(find(outer, place)?),
            };
            let does = state.does.iter().map(|task| names.task(task, place));
            let does = does.collect::<Result<Vec<_>, _>>()?;
            let score = state.score.iter();
            let score = score.map(|s| Ok((names.much(&s.of, place)?, s.from, s.to)));
            states.push(ReadyState {
                name: place.into(),
                outer,
                depth: 0,
                inner: Vec::new(),
                begins: state.begins,
                does,
                again: state.again,
                score: score.collect::<Result<_, MindError>>()?,
                ways: Vec::new(),
            });
        }
        let mut outermost = Vec::new();
        for i in 0..count {
            let mut depth = 0;
            let mut at = states[i].outer;
            while let Some(outer) = at {
                depth += 1;
                if depth >= DEEPEST {
                    return wrong("it is inside of too many others", &states[i].name);
                }
                at = states[usize::from(outer)].outer;
            }
            states[i].depth = depth as u8;
            match states[i].outer {
                Some(outer) => states[usize::from(outer)].inner.push(i as u16),
                None => outermost.push(i as u16),
            }
        }
        let mut every = Vec::new();
        for (number, way) in behaviour.ways.iter().enumerate() {
            let place = &*way.to;
            let ready = ReadyWay {
                number: number as u16,
                to: match place {
                    "" if way.back => None,
                    to => Some(find(to, place)?),
                },
                back: way.back,
                when: names.checks(&way.when, place)?,
            };
            if way.from.is_empty() {
                if way.when.is_empty() {
                    let why = "a way from every state needs a condition";
                    return wrong(why, place);
                }
                every.push(ready);
                continue;
            }
            for from in &way.from {
                let from = usize::from(find(from, place)?);
                states[from].ways.push(ready.clone());
            }
        }
        let values = behaviour.values.iter().enumerate();
        let drifts = values.clone().filter(|(_, v)| v.drifts != 0.0);
        let shared = values.filter(|(_, v)| v.whose != Whose::Own);
        Ok(Self {
            drifts: drifts.map(|(i, _)| i as u16).collect(),
            shared: shared
                .map(|(i, v)| (i as u16, v.whose, v.name.as_str().into()))
                .collect(),
            values: behaviour.values.clone(),
            states,
            begins: behaviour.begins,
            outermost,
            every,
            events: names.events,
            facts: names.facts,
            by_name,
        })
    }

    pub(crate) fn state(&self, name: &str) -> Option<u16> {
        self.by_name.get(name).copied()
    }

    pub(crate) fn value(&self, name: &str) -> Option<u16> {
        let found = self.values.iter().position(|v| v.name == name);
        found.map(|at| at as u16)
    }

    /// The names of all values.
    pub fn value_names(&self) -> impl Iterator<Item = &str> {
        self.values.iter().map(|v| v.name.as_str())
    }

    pub(crate) fn first(&self) -> Vec<Thing> {
        let first = self.values.iter().map(|v| match v.holds {
            super::file::Holds::Number => Thing::from(v.first),
            super::file::Holds::Target => Thing::Nothing,
        });
        first.collect()
    }
}
