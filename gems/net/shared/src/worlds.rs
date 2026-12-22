//! Many worlds behind one [`Host`](crate::Host).
//!
//! All connections arrive here, and each world gets a [`ServerLink`] with its own players.
//! So a world does not know that there are others, and its gems need nothing for that.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use astra_engine::prelude::*;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Sender, channel};

use crate::host::{Event, ServerEvent, ServerLink, WAITING_EVENTS};
use crate::{ClientId, PlayerId};

/// The name of a world, which is also a resource in it. It is never used again.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldId(u64);

/// A world, as one sees it from outside.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldStatus {
    /// Its name.
    pub id: WorldId,
    /// What it was opened as.
    pub kind: &'static str,
    /// Players in it, with those whose place is kept.
    pub players: usize,
    /// The most players that it takes.
    pub places: usize,
}

impl WorldStatus {
    /// Nobody else can enter.
    pub fn is_full(&self) -> bool {
        self.players >= self.places
    }
}

/// Why a world was not opened.
#[derive(Debug)]
pub enum OpenError {
    /// There is no kind with this name.
    Unknown(&'static str),
    /// Its gems do not fit together, or it panicked while it started.
    Broken(String),
    /// Its ticks have another length than those of the other worlds. Clients could not go
    /// from one to the other.
    TickRate,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(kind) => write!(f, "there is no kind of world called `{kind}`"),
            Self::Broken(reason) => write!(f, "the world does not start: {reason}"),
            Self::TickRate => f.write_str("all worlds need the same tick rate"),
        }
    }
}

impl std::error::Error for OpenError {}

struct Kind {
    places: usize,
    build: Box<dyn Fn() -> App>,
}

struct Open {
    app: App,
    kind: &'static str,
    places: usize,
    inbox: Sender<Event>,
    /// Those who have left while the inbox was full. The world has to get to know.
    owed: VecDeque<Event>,
}

type Entry = Box<dyn FnMut(PlayerId, &[WorldStatus]) -> Option<WorldId>>;

/// Runs many worlds with the clients of one [`Host`](crate::Host).
///
/// Each kind of world is an [`App`] of its own. All of them have to be built from the same
/// types and at the same tick rate, because one client plays in all of them.
///
/// - **Channels** are several worlds of one kind. The entry chooses, for example the one
///   with the fewest players.
/// - **Rooms** are opened when they are needed. One closes when a system in it raises an
///   [`ExitRequest`], or with [`close`](Self::close).
/// - **A panic** ends only the world in which it happened. Nothing in it is used again,
///   because it can be half changed. Its players are disconnected and can come back, to
///   another world. This needs `panic = "unwind"`, which is the default of Cargo.
/// - **A lost connection** keeps its place for a while, and the player comes back to the
///   same world.
///
/// ```no_run
/// use ae_gem_net::{ServerLink, Worlds};
/// use astra_engine::prelude::*;
///
/// # fn town() -> App { App::new() }
/// # fn start(link: ServerLink) -> Result<(), Box<dyn std::error::Error>> {
/// let mut worlds = Worlds::new(link);
/// worlds.kind("town", 200, town);
/// worlds.open("town")?;
/// worlds.open("town")?;
/// // The emptiest.
/// worlds.entry(|_player, worlds| {
///     let open = worlds.iter().filter(|world| !world.is_full());
///     open.min_by_key(|world| world.players).map(|world| world.id)
/// });
/// worlds.run(|_worlds| {});
/// # Ok(())
/// # }
/// ```
pub struct Worlds {
    link: ServerLink,
    kinds: HashMap<&'static str, Kind>,
    open: BTreeMap<WorldId, Open>,
    next: u64,
    entry: Entry,
    players: HashMap<ClientId, (PlayerId, WorldId)>,
    /// Places of players who are gone, and until when.
    kept: HashMap<PlayerId, (WorldId, Instant)>,
    keep: Duration,
}

impl Worlds {
    /// No worlds yet. Players enter the first that has a place, unless [`entry`](Self::entry)
    /// says something else.
    pub fn new(link: ServerLink) -> Self {
        if cfg!(panic = "abort") {
            log::warn!("built with panic = \"abort\": a panic in one world stops all of them");
        }
        Self {
            link,
            kinds: HashMap::new(),
            open: BTreeMap::new(),
            next: 1,
            entry: Box::new(|_, worlds| {
                let world = worlds.iter().find(|world| !world.is_full());
                world.map(|world| world.id)
            }),
            players: HashMap::new(),
            kept: HashMap::new(),
            keep: Duration::from_secs(60),
        }
    }

    /// Says how a kind of world is built, and how many players it takes.
    pub fn kind(
        &mut self,
        name: &'static str,
        places: usize,
        build: impl Fn() -> App + 'static,
    ) -> &mut Self {
        let build = Box::new(build);
        self.kinds.insert(name, Kind { places, build });
        self
    }

    /// Decides where a player enters. Without a world, or with one that is full, the player
    /// is sent away. It is not asked about those whose place was kept.
    pub fn entry(
        &mut self,
        choose: impl FnMut(PlayerId, &[WorldStatus]) -> Option<WorldId> + 'static,
    ) -> &mut Self {
        self.entry = Box::new(choose);
        self
    }

    /// How long the place of a player is kept whose connection has ended. Usually a minute.
    pub fn keep_places(&mut self, time: Duration) -> &mut Self {
        self.keep = time;
        self
    }

    /// Opens a world of this kind, and runs its [`Startup`].
    ///
    /// # Errors
    ///
    /// If it cannot be opened. The others go on.
    pub fn open(&mut self, kind: &'static str) -> Result<WorldId, OpenError> {
        let &Kind { places, ref build } = self.kinds.get(kind).ok_or(OpenError::Unknown(kind))?;
        let id = WorldId(self.next);
        let (inbox, events) = channel(WAITING_EVENTS);
        let start = || {
            let mut app = build();
            app.insert_resource(id)
                .insert_resource(ServerLink::new(events));
            app.run_ticks(0).map(|_| app)
        };
        let app = catch_unwind(AssertUnwindSafe(start))
            .map_err(|_| OpenError::Broken("it panicked".into()))?
            .map_err(|errors| OpenError::Broken(errors.to_string()))?;
        let delta = |app: &App| app.world().resource::<TickTime>().delta;
        let mut others = self.open.values();
        if others.next().is_some_and(|o| delta(&o.app) != delta(&app)) {
            return Err(OpenError::TickRate);
        }
        self.next += 1;
        log::info!(world = id.0, kind, "a world is open");
        let open = Open {
            app,
            kind,
            places,
            inbox,
            owed: VecDeque::new(),
        };
        self.open.insert(id, open);
        Ok(id)
    }

    /// Closes a world at once. Its players are disconnected and told why. False if it is not
    /// open.
    pub fn close(&mut self, id: WorldId, reason: &str) -> bool {
        let Some(open) = self.open.remove(&id) else {
            return false;
        };
        log::info!(world = id.0, kind = open.kind, reason, "a world is closed");
        for (&client, (_, world)) in &self.players {
            if *world == id {
                self.link.disconnect(client, reason);
            }
        }
        self.kept.retain(|_, (world, _)| *world != id);
        // After a panic, what is in it can be broken in any way.
        if catch_unwind(AssertUnwindSafe(|| drop(open))).is_err() {
            log::error!(world = id.0, "a world panicked while it was cleared away");
        }
        true
    }

    /// The worlds that are open, the oldest first.
    pub fn list(&self) -> Vec<WorldStatus> {
        let now = Instant::now();
        let kept = self.kept.values().filter(|(_, until)| *until > now);
        let taken = self.players.values().map(|(_, world)| world);
        let mut players = HashMap::<WorldId, usize>::new();
        for world in taken.chain(kept.map(|(world, _)| world)) {
            *players.entry(*world).or_default() += 1;
        }
        let status = |(&id, open): (&WorldId, &Open)| WorldStatus {
            id,
            kind: open.kind,
            players: players.get(&id).copied().unwrap_or(0),
            places: open.places,
        };
        self.open.iter().map(status).collect()
    }

    /// What is in a world, for tests and tools.
    pub fn app(&mut self, id: WorldId) -> Option<&mut App> {
        self.open.get_mut(&id).map(|open| &mut open.app)
    }

    /// Runs in real time until no world is open. `manage` is called before each step, to
    /// open and close worlds. A world that has panicked is not opened again by itself: if a
    /// player can cause it, they could do so for ever.
    pub fn run(&mut self, mut manage: impl FnMut(&mut Self)) {
        let mut before = Instant::now();
        loop {
            manage(self);
            if self.open.is_empty() {
                return;
            }
            let now = Instant::now();
            self.step(now - before);
            before = now;
            let next = self.open.values().map(|open| open.app.until_next_tick());
            let next = next.min().unwrap_or_default();
            std::thread::sleep(next.saturating_sub(before.elapsed()));
        }
    }

    /// Hands out what has arrived and runs the ticks that are due after `elapsed` real time.
    pub fn step(&mut self, elapsed: Duration) {
        self.route();
        let mut ended = Vec::new();
        for (&id, open) in &mut self.open {
            match catch_unwind(AssertUnwindSafe(|| open.app.advance(elapsed))) {
                Ok(None) => {}
                Ok(Some(_)) => ended.push((id, "the world has closed")),
                Err(_) => {
                    log::error!(world = id.0, kind = open.kind, "a world has panicked");
                    ended.push((id, "the world has stopped because of an error"));
                }
            }
        }
        for (id, reason) in ended {
            self.close(id, reason);
        }
    }

    fn route(&mut self) {
        for open in self.open.values_mut() {
            while let Some(event) = open.owed.pop_front() {
                if let Err(error) = open.inbox.try_send(event) {
                    open.owed.push_front(error.into_inner());
                    break;
                }
            }
        }
        while let Some(event) = self.link.receive() {
            match event {
                ServerEvent::Joined(client, player) => self.enter(client, player),
                ServerEvent::Left(client, _) => {
                    let Some((player, world)) = self.players.remove(&client) else {
                        continue;
                    };
                    if self.open.contains_key(&world) {
                        self.kept
                            .insert(player, (world, Instant::now() + self.keep));
                    }
                    self.hand_over(client, world, Event::Other(event));
                }
                ServerEvent::Message(client, _) | ServerEvent::Datagram(client, _) => {
                    if let Some(&(_, world)) = self.players.get(&client) {
                        self.hand_over(client, world, Event::Other(event));
                    }
                }
            }
        }
    }

    fn enter(&mut self, client: ClientId, player: PlayerId) {
        let now = Instant::now();
        self.kept.retain(|_, (_, until)| *until > now);
        let kept = self.kept.remove(&player).map(|(world, _)| world);
        let world = kept.or_else(|| {
            let worlds = self.list();
            let chosen = (self.entry)(player, &worlds)?;
            let is_free = |world: &&WorldStatus| world.id == chosen && !world.is_full();
            worlds.iter().find(is_free).map(|world| world.id)
        });
        let outbox = self.link.outbox(client).cloned();
        let (Some(world), Some(outbox)) = (world, outbox) else {
            return self.link.disconnect(client, "there is no place left");
        };
        self.players.insert(client, (player, world));
        self.hand_over(client, world, Event::Joined(client, player, outbox));
    }

    fn hand_over(&mut self, client: ClientId, world: WorldId, event: Event) {
        let Some(open) = self.open.get_mut(&world) else {
            return;
        };
        let Err(TrySendError::Full(event)) = open.inbox.try_send(event) else {
            return;
        };
        match event {
            // The next one replaces it.
            Event::Other(ServerEvent::Datagram(..)) => {}
            Event::Other(ServerEvent::Left(..)) => open.owed.push_back(event),
            // Messages must not get lost.
            _ => self.link.disconnect(client, "the world does not keep up"),
        }
    }
}
