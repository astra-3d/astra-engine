//! The behaviour that is open, and everything that the parts of the panel share.

use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use ae_editor::astra::reactive::{Signal, batch, effect, signal, untrack};
use ae_editor::{Desk, Opened, Saved};
use ae_gem_ai::mind::{
    Abilities, Behaviour, Brain, Holds, INNER, Ready, State, Step, Task, Thing, change_behaviour,
};
use astra_engine_client::prelude::{Entity, Name, World};
use astra_engine_client::scene::Shown;
use astra_engine_client::script::Notes;

use crate::wires::{self, Arrow, Cards};
use crate::{ENDING, edit};

/// How many frames of the game go by until all characters are counted again.
const COUNTS: u32 = 15;
/// The most characters that can be chosen from.
const MOST: usize = 300;

/// The file of a behaviour.
#[derive(Clone, Default, PartialEq)]
pub struct Doc(pub Behaviour);

impl Saved for Doc {
    fn text(&self) -> String {
        self.0.to_text()
    }
    fn read(text: &str) -> Result<Self, String> {
        let read = Behaviour::from_text(text);
        read.map(Self).map_err(|e| e.to_string())
    }
}

/// What goes on in the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Live {
    /// Who is shown.
    pub who: Option<(Entity, String)>,
    /// The states in which it is, and for how many seconds, from the outside to the inside.
    pub path: Vec<(String, f32)>,
    pub tasks: Vec<&'static str>,
    pub values: Vec<(String, String)>,
    /// The last ways that it has gone, the oldest first.
    pub trail: Vec<Step>,
}

/// Who follows the behaviour in the game.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crowd {
    /// The first of them, with their names.
    pub all: Vec<(Entity, String)>,
    pub count: usize,
    /// How many are in each state.
    pub states: BTreeMap<String, usize>,
}

/// The behaviour that is open. Copies are the same one.
#[derive(Clone, Copy)]
pub struct Work {
    pub desk: Desk,
    pub open: Opened<Doc>,
    pub cards: Signal<Rc<Cards>>,
    /// The cards that are selected.
    pub chosen: Signal<BTreeSet<u64>>,
    /// The arrow that is selected, if no card is.
    pub arrow: Signal<Option<Arrow>>,
    /// States that were copied.
    pub copied: Signal<Option<Rc<Behaviour>>>,
    /// What the project can do and ask.
    pub can: Signal<Rc<Abilities>>,
    /// What stands in the way of following it.
    pub trouble: Signal<Option<String>>,
    pub live: Signal<Live>,
    pub crowd: Signal<Crowd>,
    /// Somebody who was chosen by hand.
    pub picked: Signal<Option<Entity>>,
    /// What was sent to the game last, without places.
    sent: Signal<Option<Rc<Behaviour>>>,
}

/// A behaviour without what only an editor needs.
fn bare(it: &Behaviour) -> Behaviour {
    let mut it = it.clone();
    it.at = None;
    it.states.iter_mut().for_each(|s| s.at = None);
    it
}

impl Work {
    pub fn new(desk: Desk) -> Self {
        let work = Self {
            desk,
            open: Opened::new(desk),
            cards: signal(Rc::default()),
            chosen: signal(BTreeSet::new()),
            arrow: signal(None),
            copied: signal(None),
            can: signal(Rc::default()),
            trouble: signal(None),
            live: signal(Live::default()),
            crowd: signal(Crowd::default()),
            picked: signal(None),
            sent: signal(None),
        };
        effect(move || {
            let doc = work.open.get();
            let path = work.open.path();
            work.cards.set(Rc::new(Cards::new(&doc.0)));
            untrack(|| {
                if path.is_some() {
                    work.check(&doc.0);
                }
            });
        });
        // What goes on in the game, once for each of its frames.
        effect(move || {
            let frame = work.desk.frames();
            let plays = work.desk.is_playing() && work.open.path().is_some();
            let _ = (work.picked.get(), work.desk.selected());
            untrack(|| {
                if plays {
                    work.watch(frame);
                } else {
                    work.live.set_if_changed(Live::default());
                    work.crowd.set_if_changed(Crowd::default());
                    work.sent.set(None);
                }
            });
        });
        work
    }

    /// Another file was opened.
    pub fn begin(self) {
        batch(|| {
            self.choose([]);
            self.picked.set(None);
            self.sent.set(None);
            self.crowd.set(Crowd::default());
            self.live.set(Live::default());
        });
    }

    /// Selects states and nothing else.
    pub fn choose(self, states: impl IntoIterator<Item = usize>) {
        batch(|| {
            self.arrow.set_if_changed(None);
            let cards = states.into_iter().map(wires::card).collect();
            self.chosen.set_if_changed(cards);
        });
    }

    /// Changes the behaviour, see [`Opened::edit`].
    pub fn edit(self, key: &str, change: impl FnOnce(&mut Behaviour)) {
        self.open.edit(key, |doc| change(&mut doc.0));
    }

    /// Asks something about it. It is followed.
    pub fn with<R>(self, ask: impl FnOnce(&Behaviour) -> R) -> R {
        self.open.with(|doc| ask(&doc.0))
    }

    /// Makes a new file with a behaviour that does something already.
    pub fn create(self) {
        let state = |name: &str, what: &str| State {
            name: name.into(),
            does: vec![Task {
                what: what.into(),
                ..Task::default()
            }],
            ..State::default()
        };
        let new = Behaviour {
            states: vec![state("Wait", "wait"), state("Wander", "wander")],
            ways: vec![ae_gem_ai::mind::Way {
                from: vec!["Wait".into()],
                to: "Wander".into(),
                ..Default::default()
            }],
            ..Behaviour::default()
        };
        self.open
            .create("behaviours", "behaviour", ENDING[0], &Doc(new));
    }

    /// Finds out whether it can be followed, and lets the game follow it.
    fn check(self, it: &Behaviour) {
        let can = self
            .desk
            .edited(|world| world.get_resource::<Abilities>().cloned());
        let Some(can) = can else {
            let text = "The project has no gem for behaviours";
            self.trouble.set_if_changed(Some(text.into()));
            return;
        };
        let folder = self.desk.folder();
        let load = |file: &str| Behaviour::read(folder.join(file));
        let whole = it.clone().whole(&load);
        let ready = whole.and_then(|whole| Ready::new(&whole, &can));
        let is_other = self.can.with(|old| {
            let names = |can: &Abilities| {
                let facts = can.facts().iter().map(|f| f.name);
                can.tasks()
                    .iter()
                    .map(|t| t.name)
                    .chain(facts)
                    .collect::<Vec<_>>()
            };
            names(old) != names(&can)
        });
        if is_other {
            self.can.set(Rc::new(can));
        }
        let trouble = ready.err().map(|e| e.to_string());
        if trouble.is_none() && self.desk.is_playing() {
            self.send(it);
        }
        self.trouble.set_if_changed(trouble);
    }

    fn send(self, it: &Behaviour) {
        let new = bare(it);
        let is_same = self.sent.with(|old| old.as_deref() == Some(&new));
        let Some(path) = self.open.path().filter(|_| !is_same) else {
            return;
        };
        // The game has read the file, so only a change is news to it.
        if self.sent.with(Option::is_some) {
            let sent = self.desk.game(|world| change_behaviour(world, &path, &new));
            if let Some(Err(e)) = sent {
                self.desk.complain(format!("{path}: {e}"));
            }
        }
        self.sent.set(Some(Rc::new(new)));
    }

    /// Looks at somebody who follows it in the game.
    fn watch(self, frame: u32) {
        let Some(path) = self.open.path() else {
            return;
        };
        if self.sent.with(Option::is_none) {
            self.sent.set(Some(Rc::new(self.with(bare))));
        }
        let counts = frame.is_multiple_of(COUNTS) || self.crowd.with(|c| c.count == 0);
        let (picked, selected) = (self.picked.get(), self.desk.selected());
        let seen = self.desk.game(|world| {
            let crowd = counts.then(|| crowd(world, &path));
            let follows =
                |who: &Entity| (world.get::<Brain>(*who)).is_some_and(|b| b.file() == path);
            let watched = world.get_resource::<Notes>().map(|n| n.watched().to_vec());
            let selected = selected.and_then(|id| world.get_resource::<Shown>()?.entity(id));
            let first = match &crowd {
                Some(crowd) => crowd.all.first().map(|(who, _)| *who),
                None => self.crowd.with(|c| c.all.first().map(|(who, _)| *who)),
            };
            let wishes = [picked, selected].into_iter().flatten();
            let wishes = wishes.chain(watched.into_iter().flatten()).chain(first);
            let who = wishes.into_iter().find(follows);
            (crowd, who.map(|who| live(world, who)).unwrap_or_default())
        });
        let Some((crowd, live)) = seen else { return };
        batch(|| {
            self.live.set_if_changed(live);
            if let Some(crowd) = crowd {
                self.crowd.set_if_changed(crowd);
            }
        });
    }

    /// Everything that can be asked for a number, or for a target.
    pub fn names(self, targets: bool) -> Vec<String> {
        let own = self.with(|it| {
            let is_own = |v: &&ae_gem_ai::mind::Own| (v.holds == Holds::Target) == targets;
            let own = it.values.iter().filter(is_own).map(|v| v.name.clone());
            own.collect::<Vec<_>>()
        });
        let inner = INNER
            .iter()
            .filter(|(_, is_target, _)| *is_target == targets);
        let inner = inner.map(|(name, ..)| (*name).to_owned());
        let facts = self.can.with(|can| {
            let facts = can.facts().iter().filter(|f| f.is_target == targets);
            facts.map(|f| f.name.to_owned()).collect::<Vec<_>>()
        });
        own.into_iter().chain(inner).chain(facts).collect()
    }

    /// The same, whatever it is.
    pub fn all_names(self) -> Vec<String> {
        let mut all = self.names(false);
        all.extend(self.names(true));
        all
    }

    /// Goes back to a state, or away from one that is no longer there.
    pub fn step(self, is_back: bool) {
        self.open.step(is_back);
        let count = untrack(|| self.with(|it| it.states.len()));
        let is_there = |s: Option<usize>| s.is_none_or(|s| s < count);
        let gone = self.arrow.get_untracked();
        if gone.is_some_and(|a| !is_there(a.from) || !is_there(Some(a.to))) {
            self.arrow.set(None);
        }
        let left = self.chosen.get_untracked();
        let left = left.into_iter().filter(|c| is_there(wires::state(*c)));
        self.chosen.set_if_changed(left.collect());
    }

    /// Adds a value under a free name.
    pub fn add_value(self) {
        self.edit("", |it| {
            let name = edit::free_name("value", |n| it.values.iter().any(|v| v.name == n));
            it.values.push(ae_gem_ai::mind::Own {
                name,
                ..Default::default()
            });
        });
    }
}

fn name_of(world: &World, who: Entity) -> String {
    let name = world.get::<Name>(who);
    name.map_or_else(|| format!("Object {}", who.index()), |n| n.to_string())
}

fn crowd(world: &mut World, path: &str) -> Crowd {
    let mut crowd = Crowd::default();
    let mut brains = world.query::<(Entity, &Brain)>();
    let mut all = Vec::new();
    for (who, brain) in brains.iter(world).filter(|(_, b)| b.file() == path) {
        crowd.count += 1;
        if all.len() < MOST {
            all.push(who);
        }
        for state in brain.path() {
            // Without making a text for each of thousands.
            match crowd.states.get_mut(state) {
                Some(count) => *count += 1,
                None => _ = crowd.states.insert(state.to_owned(), 1),
            }
        }
    }
    crowd.all = all.into_iter().map(|w| (w, name_of(world, w))).collect();
    crowd
}

fn live(world: &World, who: Entity) -> Live {
    let Some(brain) = world.get::<Brain>(who) else {
        return Live::default();
    };
    let path = brain.path().into_iter();
    let values = brain.values().into_iter().map(|(name, thing)| {
        let thing = match thing {
            Thing::Nothing => "nothing".into(),
            Thing::Number(number) => format!("{number:.2}"),
            Thing::Place(at) => format!("{:.1}", at.local),
            Thing::Object(who) => name_of(world, who),
        };
        (name.to_owned(), thing)
    });
    Live {
        who: Some((who, name_of(world, who))),
        path: path.map(|s| (s.to_owned(), brain.seconds_in(s))).collect(),
        tasks: brain.tasks(),
        values: values.collect(),
        trail: brain.trail(),
    }
}
