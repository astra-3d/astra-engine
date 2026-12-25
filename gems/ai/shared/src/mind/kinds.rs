//! What there is to do, and what can be asked. Gems and scripts add their own.

use std::any::Any;
use std::fmt;
use std::sync::Arc;

use astra_engine::prelude::*;

use super::brain::{Change, Core};
use crate::Does;
use crate::sense::Memory;

/// The most settings that a kind of task has.
pub const MOST_SETTINGS: usize = 10;

/// What a value of a behaviour is at a moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Thing {
    /// There is none.
    #[default]
    Nothing,
    /// A number, or on and off, which are 1 and 0.
    Number(f32),
    /// A place in the world.
    Place(Position),
    /// Another object.
    Object(Entity),
}

impl Thing {
    /// Whether it is something, and not 0.
    pub fn is_on(self) -> bool {
        !matches!(self, Self::Nothing) && self != Self::Number(0.0)
    }

    /// The number that it is. An object or a place counts as 1.
    pub fn number(self) -> f32 {
        match self {
            Self::Nothing => 0.0,
            Self::Number(number) => number,
            Self::Place(_) | Self::Object(_) => 1.0,
        }
    }

    /// The object that it is.
    pub fn object(self) -> Option<Entity> {
        match self {
            Self::Object(who) => Some(who),
            _ => None,
        }
    }
}

impl From<f32> for Thing {
    fn from(number: f32) -> Self {
        // A number that is none would never go away again.
        Self::Number(if number.is_finite() { number } else { 0.0 })
    }
}

impl From<bool> for Thing {
    fn from(is_on: bool) -> Self {
        Self::Number(f32::from(u8::from(is_on)))
    }
}

impl From<Entity> for Thing {
    fn from(who: Entity) -> Self {
        Self::Object(who)
    }
}

impl From<Position> for Thing {
    fn from(place: Position) -> Self {
        Self::Place(place)
    }
}

impl<T: Into<Self>> From<Option<T>> for Thing {
    fn from(it: Option<T>) -> Self {
        it.map_or(Self::Nothing, Into::into)
    }
}

/// Something that a kind of task can be set to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setting {
    /// Its name in files. Changing it breaks them.
    pub key: &'static str,
    /// Its name for people.
    pub name: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    /// What it takes.
    pub takes: Takes,
}

/// What a [`Setting`] takes, with what it is if nothing is set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Takes {
    /// On or off.
    Switch(bool),
    /// A number, or the name of a value.
    Number {
        /// What it is if nothing is set.
        usual: f32,
        /// The least and the greatest.
        range: (f32, f32),
        /// Such as `m`, or nothing.
        unit: &'static str,
    },
    /// Three numbers, such as a way.
    Vector([f32; 3]),
    /// Any text.
    Text(&'static str),
    /// One of several names. The first one is the usual one.
    Choice(&'static [&'static str]),
    /// The path of a file in the project, with one of these endings.
    File(&'static [&'static str]),
    /// An object or a place, by the name of a value or a [`Fact`].
    Target(&'static str),
    /// The name of a value of the behaviour, which the task changes.
    Value,
}

impl Setting {
    /// A setting of any kind.
    pub const fn new(
        key: &'static str,
        name: &'static str,
        about: &'static str,
        takes: Takes,
    ) -> Self {
        Self {
            key,
            name,
            about,
            takes,
        }
    }

    /// A number.
    pub const fn number(
        key: &'static str,
        name: &'static str,
        about: &'static str,
        usual: f32,
        range: (f32, f32),
        unit: &'static str,
    ) -> Self {
        let takes = Takes::Number { usual, range, unit };
        Self::new(key, name, about, takes)
    }

    /// An object or a place.
    pub const fn target(
        key: &'static str,
        name: &'static str,
        about: &'static str,
        usual: &'static str,
    ) -> Self {
        Self::new(key, name, about, Takes::Target(usual))
    }
}

/// What a setting is, if it does not change.
#[derive(Clone, Debug, Default)]
pub(crate) enum Taken {
    #[default]
    None,
    Thing(Thing, Option<Position>),
    Vector(Vec3),
    Text(Arc<str>),
    /// Which value it changes.
    Own(u16),
}

/// What a setting is at a moment.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Now<'a> {
    Fixed(&'a Taken),
    Read(Thing, Option<Position>),
}

impl Now<'_> {
    pub const NONE: Now<'static> = Now::Fixed(&Taken::None);

    pub fn keep(self) -> Taken {
        match self {
            Self::Fixed(taken) => taken.clone(),
            Self::Read(thing, place) => Taken::Thing(thing, place),
        }
    }
}

/// A task that goes on: what it is set to, and what it remembers.
pub struct Job<'a> {
    pub(crate) settings: &'static [Setting],
    pub(crate) taken: [Now<'a>; MOST_SETTINGS],
    pub(crate) core: &'a mut Core,
    pub(crate) names: &'a super::ready::Ready,
    pub(crate) memo: &'a mut Option<Box<dyn Any + Send + Sync>>,
    pub(crate) seconds: f32,
    pub(crate) is_first: bool,
}

impl fmt::Debug for Job<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Job")
            .field("taken", &self.taken)
            .field("seconds", &self.seconds)
            .finish_non_exhaustive()
    }
}

impl Job<'_> {
    fn fixed(&self, key: &str) -> &Taken {
        let at = self.settings.iter().position(|s| s.key == key);
        match at.map(|at| &self.taken[at]) {
            Some(Now::Fixed(taken)) => taken,
            _ => &Taken::None,
        }
    }

    fn thing(&self, key: &str) -> (Thing, Option<Position>) {
        let at = self.settings.iter().position(|s| s.key == key);
        match at.map(|at| self.taken[at]) {
            Some(Now::Read(thing, place) | Now::Fixed(&Taken::Thing(thing, place))) => {
                (thing, place)
            }
            _ => (Thing::Nothing, None),
        }
    }

    /// A number that it is set to. 0 if there is no such setting.
    pub fn number(&self, key: &str) -> f32 {
        self.thing(key).0.number()
    }

    /// Whether something is on.
    pub fn is_on(&self, key: &str) -> bool {
        self.thing(key).0.is_on()
    }

    /// A text, a choice or a file.
    pub fn text(&self, key: &str) -> &str {
        match self.fixed(key) {
            Taken::Text(text) => text,
            _ => "",
        }
    }

    /// Three numbers.
    pub fn vector(&self, key: &str) -> Vec3 {
        match self.fixed(key) {
            Taken::Vector(vector) => *vector,
            _ => Vec3::ZERO,
        }
    }

    /// An object or a place, whichever it is.
    pub fn target(&self, key: &str) -> Thing {
        self.thing(key).0
    }

    /// The object of a target.
    pub fn object(&self, key: &str) -> Option<Entity> {
        self.target(key).object()
    }

    /// Where a target is. For an enemy that is where it was noticed last.
    pub fn place(&self, key: &str) -> Option<Position> {
        self.thing(key).1
    }

    /// For how many seconds it has been going on.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    /// Whether this is its first tick.
    pub fn is_first(&self) -> bool {
        self.is_first
    }

    /// Something of its own that it remembers until it is over.
    pub fn memo<T: Any + Default + Send + Sync>(&mut self) -> &mut T {
        if !self.memo.as_ref().is_some_and(|m| m.is::<T>()) {
            *self.memo = Some(Box::<T>::default());
        }
        let memo = self.memo.as_mut().and_then(|m| m.downcast_mut());
        memo.expect("it was just made")
    }

    /// Changes the value that is named by a setting.
    pub fn change(&mut self, key: &str, to: impl Into<Thing>) {
        if let Taken::Own(value) = *self.fixed(key) {
            self.core.change(self.names, value, Change::To(to.into()));
        }
    }

    /// Adds to the number that is named by a setting.
    pub fn add(&mut self, key: &str, more: f32) {
        if let Taken::Own(value) = *self.fixed(key) {
            self.core.change(self.names, value, Change::By(more));
        }
    }

    /// Lets something happen, for the ways that wait for it.
    pub fn fire(&mut self, name: &str) {
        self.core.fire(self.names, name, Thing::Nothing);
    }

    pub(crate) fn answer(&mut self) -> Option<Does> {
        self.core.answer.take()
    }
}

pub(crate) type Crowds = dyn Fn(&mut One<'_>, &mut Job<'_>) -> Does + Send + Sync;
pub(crate) type Alone = dyn Fn(&mut Me<'_>, &mut Job<'_>) -> Does + Send + Sync;
pub(crate) type Leaves = dyn Fn(&mut One<'_>, &mut Job<'_>) + Send + Sync;

#[derive(Clone)]
pub(crate) enum Acts {
    Crowd(Arc<Crowds>),
    Alone(Arc<Alone>),
}

/// A kind of task, which every behaviour can use by its name.
///
/// ```
/// use ae_gem_ai::Does;
/// use ae_gem_ai::mind::{AddMind, Setting, TaskKind};
/// use astra_engine::prelude::*;
///
/// const HOW: &[Setting] =
///     &[Setting::number("high", "High", "How far it goes up.", 1.0, (0.0, 10.0), "m")];
///
/// let mut app = App::new();
/// app.add_task(TaskKind::new("float", "Floats up.", HOW, |me, job| {
///     me.walk(Vec3::Y * me.delta());
///     if job.seconds() > job.number("high") { Does::Done } else { Does::Busy }
/// }));
/// ```
#[derive(Clone)]
pub struct TaskKind {
    /// Its name in files and for people. Changing it breaks files.
    pub name: &'static str,
    /// What it does, in a sentence.
    pub about: &'static str,
    /// With which others it is shown.
    pub group: &'static str,
    /// What it can be set to, up to [`MOST_SETTINGS`].
    pub settings: &'static [Setting],
    /// It never ends by itself.
    pub is_endless: bool,
    pub(crate) acts: Acts,
    pub(crate) leaves: Option<Arc<Leaves>>,
}

impl fmt::Debug for TaskKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("TaskKind").field(&self.name).finish()
    }
}

impl TaskKind {
    fn with(
        name: &'static str,
        about: &'static str,
        settings: &'static [Setting],
        acts: Acts,
    ) -> Self {
        assert!(
            settings.len() <= MOST_SETTINGS,
            "{name} has too many settings"
        );
        Self {
            name,
            about,
            group: "Project",
            settings,
            is_endless: false,
            acts,
            leaves: None,
        }
    }

    /// A task that is done by thousands at the same time. It is called in every tick until it is
    /// done or has failed.
    pub fn new(
        name: &'static str,
        about: &'static str,
        settings: &'static [Setting],
        act: impl Fn(&mut One<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static,
    ) -> Self {
        Self::with(name, about, settings, Acts::Crowd(Arc::new(act)))
    }

    /// A task that can change everything in the world. Those run one after the other, once all
    /// others have run, so they are for what is rare.
    pub fn alone(
        name: &'static str,
        about: &'static str,
        settings: &'static [Setting],
        act: impl Fn(&mut Me<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static,
    ) -> Self {
        Self::with(name, about, settings, Acts::Alone(Arc::new(act)))
    }

    /// Does something when the task ends, also if it is interrupted.
    #[must_use]
    pub fn on_leave(
        mut self,
        act: impl Fn(&mut One<'_>, &mut Job<'_>) + Send + Sync + 'static,
    ) -> Self {
        self.leaves = Some(Arc::new(act));
        self
    }

    /// Shows it together with others.
    #[must_use]
    pub fn in_group(mut self, group: &'static str) -> Self {
        self.group = group;
        self
    }

    /// Says that it never ends by itself, so that nobody waits for it.
    #[must_use]
    pub fn endless(mut self) -> Self {
        self.is_endless = true;
        self
    }
}

/// Something that every behaviour can ask by its name, such as how far away the enemy is.
///
/// ```
/// use ae_gem_ai::mind::{AddMind, Fact};
/// use astra_engine::prelude::*;
///
/// let mut app = App::new();
/// app.add_fact(Fact::number("height", "How high it is, in metres.", |me| me.position().y));
/// ```
#[derive(Clone)]
pub struct Fact {
    /// Its name in files and for people. Changing it breaks files.
    pub name: &'static str,
    /// What it is, in a sentence.
    pub about: &'static str,
    /// It is an object or a place, and not a number.
    pub is_target: bool,
    pub(crate) ask: Arc<dyn Fn(&mut One<'_>) -> Thing + Send + Sync>,
}

impl fmt::Debug for Fact {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Fact").field(&self.name).finish()
    }
}

impl Fact {
    /// A number.
    pub fn number(
        name: &'static str,
        about: &'static str,
        ask: impl Fn(&mut One<'_>) -> f32 + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            about,
            is_target: false,
            ask: Arc::new(move |me| ask(me).into()),
        }
    }

    /// Something that is so or not.
    pub fn switch(
        name: &'static str,
        about: &'static str,
        ask: impl Fn(&mut One<'_>) -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            about,
            is_target: false,
            ask: Arc::new(move |me| ask(me).into()),
        }
    }

    /// An object or a place, or nothing.
    pub fn target<T: Into<Thing>>(
        name: &'static str,
        about: &'static str,
        ask: impl Fn(&mut One<'_>) -> T + Send + Sync + 'static,
    ) -> Self {
        Self {
            name,
            about,
            is_target: true,
            ask: Arc::new(move |me| ask(me).into()),
        }
    }
}

/// All kinds of tasks and facts that an application has.
#[derive(Resource, Clone, Debug, Default)]
pub struct Abilities {
    pub(crate) tasks: Vec<TaskKind>,
    pub(crate) facts: Vec<Fact>,
}

impl Abilities {
    /// All kinds of tasks.
    pub fn tasks(&self) -> &[TaskKind] {
        &self.tasks
    }

    /// Everything that can be asked, without what belongs to the behaviour itself, see
    /// [`INNER`](super::INNER).
    pub fn facts(&self) -> &[Fact] {
        &self.facts
    }

    /// The kind of task with a name.
    pub fn task(&self, name: &str) -> Option<&TaskKind> {
        self.tasks.iter().find(|t| t.name == name)
    }
}

/// Adds tasks and facts to an application.
pub trait AddMind {
    /// Adds a kind of task. One with the same name is replaced.
    fn add_task(&mut self, task: TaskKind) -> &mut Self;
    /// Adds a fact. One with the same name is replaced.
    fn add_fact(&mut self, fact: Fact) -> &mut Self;
}

impl AddMind for App {
    fn add_task(&mut self, task: TaskKind) -> &mut Self {
        let mut all = self.world_mut().get_resource_or_init::<Abilities>();
        all.tasks.retain(|t| t.name != task.name);
        all.tasks.push(task);
        self
    }

    fn add_fact(&mut self, fact: Fact) -> &mut Self {
        let mut all = self.world_mut().get_resource_or_init::<Abilities>();
        all.facts.retain(|f| f.name != fact.name);
        all.facts.push(fact);
        self
    }
}

/// Where a target is, as far as somebody knows.
pub(crate) fn place_of(me: &One<'_>, thing: Thing) -> Option<Position> {
    match thing {
        Thing::Place(place) => Some(place),
        Thing::Object(who) => {
            let known = me.get::<Memory>().and_then(|m| m.of(who));
            known.map(|k| k.place).or_else(|| me.place_of(who))
        }
        Thing::Nothing | Thing::Number(_) => None,
    }
}
