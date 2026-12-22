//! Many worlds behind one [`Host`](crate::Host).
//!
//! All connections arrive here, and each world gets a [`ServerLink`] with its own players.
//! So a world does not know that there are others, and its gems need nothing for that.

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::ops::Bound;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use astra_engine::prelude::*;
use bytes::Bytes;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::mpsc::{Sender, channel};

use crate::host::{Event, Outbox, ServerEvent, ServerLink, WAITING_EVENTS};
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
    /// There are as many as there may be: see [`Worlds::most`].
    TooMany,
}

impl std::fmt::Display for OpenError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unknown(kind) => write!(f, "there is no kind of world called `{kind}`"),
            Self::Broken(reason) => write!(f, "the world does not start: {reason}"),
            Self::TickRate => f.write_str("all worlds need the same tick rate"),
            Self::TooMany => f.write_str("too many worlds are open"),
        }
    }
}

impl std::error::Error for OpenError {}

/// What a world wants from the others.
pub(crate) enum Request {
    Open(WorldId, &'static str),
    Travel(ClientId, WorldId),
    /// Everything that a player has. It is not in the world any more.
    Luggage(ClientId, Bytes),
    /// The client and its luggage are in the world.
    Accepted(ClientId),
}

/// The way from a world to [`Worlds`].
pub(crate) struct Hub {
    requests: mpsc::Sender<Request>,
    shared: Arc<Shared>,
}

struct Shared {
    next: AtomicU64,
    /// Only held to take or replace it.
    directory: Mutex<Arc<[WorldStatus]>>,
}

impl Shared {
    fn name(&self) -> WorldId {
        WorldId(self.next.fetch_add(1, Ordering::Relaxed))
    }
}

impl Hub {
    pub fn ask(&self, request: Request) {
        // Without anyone who listens, the world is about to end.
        let _ = self.requests.send(request);
    }

    pub fn open(&self, kind: &'static str) -> WorldId {
        let id = self.shared.name();
        self.ask(Request::Open(id, kind));
        id
    }

    pub fn worlds(&self) -> Arc<[WorldStatus]> {
        self.shared
            .directory
            .lock()
            .expect("no panic while held")
            .clone()
    }
}

struct Kind {
    places: usize,
    build: Box<dyn Fn() -> App>,
}

struct Open {
    app: App,
    kind: &'static str,
    places: usize,
    inbox: Sender<Event>,
    /// What came while the inbox was full and must not get lost.
    owed: VecDeque<Event>,
    requests: mpsc::Receiver<Request>,
}

impl Open {
    fn tick(&self) -> u64 {
        self.app.world().resource::<TickTime>().tick
    }
}

/// A client that has a world. At every moment, one place has what the player owns: the world,
/// or `Coming` until the next world has taken it.
struct Session {
    player: PlayerId,
    world: WorldId,
    epoch: u8,
    /// Worlds that the client has not noticed yet. Its messages are about an older one.
    unconfirmed: u32,
    stage: Stage,
}

enum Stage {
    Here,
    /// It has a place in the other world, and is still in this one.
    Leaving(WorldId),
    /// Its world has not taken it in yet. If that never happens, it goes back.
    Coming {
        from: Option<WorldId>,
        luggage: Bytes,
    },
}

/// The place of a player whose connection has ended.
struct Seat {
    world: WorldId,
    until: Instant,
    left: ClientId,
    /// None until the world has handed it over. Before that, the player cannot come back.
    luggage: Option<Bytes>,
    back: Option<Back>,
}

impl Seat {
    fn is_kept(&self, now: Instant) -> bool {
        self.until > now || self.luggage.is_none()
    }
}

/// A player who is back too early.
struct Back {
    client: ClientId,
    messages: Vec<Bytes>,
}

/// A client that says more than this before it is in a world is not one of ours.
const EARLY_MESSAGES: usize = 64;

/// At least so long, someone can come back to what a world that broke did not take.
const RESCUED: Duration = Duration::from_secs(60);

type Choose = Box<dyn FnMut(PlayerId, &[WorldStatus]) -> Option<WorldId>>;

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
/// - **Moving**: a rule sends a player to another world with [`ServerLink::travel`], over the
///   same connection. What the player has is always in one place only. If something fails on
///   the way, it can be lost with the world that has it, and never exists twice.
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
    shared: Arc<Shared>,
    entry: Choose,
    sessions: HashMap<ClientId, Session>,
    seats: HashMap<PlayerId, Seat>,
    keep: Duration,
    most: usize,
    /// Someone has come or gone since the directory was written.
    is_changed: bool,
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
            shared: Arc::new(Shared {
                next: AtomicU64::new(1),
                directory: Mutex::new(Arc::new([])),
            }),
            entry: Box::new(|_, worlds| {
                let world = worlds.iter().find(|world| !world.is_full());
                world.map(|world| world.id)
            }),
            sessions: HashMap::new(),
            seats: HashMap::new(),
            keep: Duration::from_secs(60),
            most: 1_000,
            is_changed: false,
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

    /// How many worlds can be open at once, so that a mistake in a rule cannot fill the
    /// memory. Usually 1,000.
    pub fn most(&mut self, worlds: usize) -> &mut Self {
        self.most = worlds;
        self
    }

    /// Opens a world of this kind, and runs its [`Startup`].
    ///
    /// # Errors
    ///
    /// If it cannot be opened. The others go on.
    pub fn open(&mut self, kind: &'static str) -> Result<WorldId, OpenError> {
        let id = self.shared.name();
        self.open_as(id, kind).map(|()| id)
    }

    fn open_as(&mut self, id: WorldId, kind: &'static str) -> Result<(), OpenError> {
        if self.open.len() >= self.most {
            return Err(OpenError::TooMany);
        }
        let &Kind { places, ref build } = self.kinds.get(kind).ok_or(OpenError::Unknown(kind))?;
        let (inbox, events) = channel(WAITING_EVENTS);
        let (sender, requests) = mpsc::channel();
        let hub = Hub {
            requests: sender,
            shared: self.shared.clone(),
        };
        let start = || {
            let mut app = build();
            app.insert_resource(id)
                .insert_resource(ServerLink::in_hub(events, hub));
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
        log::info!(world = id.0, kind, "a world is open");
        let open = Open {
            app,
            kind,
            places,
            inbox,
            owed: VecDeque::new(),
            requests,
        };
        self.open.insert(id, open);
        self.is_changed = true;
        Ok(())
    }

    /// Closes a world at once. Its players are disconnected and told why. False if it is not
    /// open.
    pub fn close(&mut self, id: WorldId, reason: &str) -> bool {
        let Some(open) = self.open.remove(&id) else {
            return false;
        };
        log::info!(world = id.0, kind = open.kind, reason, "a world is closed");
        let Self {
            link,
            open: others,
            sessions,
            seats,
            ..
        } = self;
        for (_, seat) in seats.extract_if(|_, seat| seat.world == id) {
            if let Some(back) = seat.back {
                link.disconnect(back.client, reason);
            }
        }
        for (client, session) in sessions.extract_if(|_, session| session.world == id) {
            link.disconnect(client, reason);
            // What it had never got to this world. The player finds it where it was, and is
            // not sent there at once: if it broke this world, it could break the next.
            if let Stage::Coming { from, luggage } = session.stage
                && let Some(world) = from.filter(|from| others.contains_key(from))
            {
                let seat = Seat {
                    world,
                    until: Instant::now() + self.keep.max(RESCUED),
                    left: client,
                    luggage: Some(luggage),
                    back: None,
                };
                seats.insert(session.player, seat);
            }
        }
        self.is_changed = true;
        // After a panic, what is in it can be broken in any way.
        if catch_unwind(AssertUnwindSafe(|| drop(open))).is_err() {
            log::error!(world = id.0, "a world panicked while it was cleared away");
        }
        true
    }

    /// The worlds that are open, the oldest first.
    pub fn list(&self) -> Vec<WorldStatus> {
        let now = Instant::now();
        let seats = self.seats.values().filter(|seat| seat.is_kept(now));
        // Someone on the way takes a place at both ends.
        let taken = self.sessions.values().flat_map(|session| {
            let other = match session.stage {
                Stage::Here => None,
                Stage::Leaving(to) => Some(to),
                Stage::Coming { from, .. } => from,
            };
            [Some(session.world), other]
        });
        let taken = taken.flatten();
        let mut players = HashMap::<WorldId, usize>::new();
        for world in taken.chain(seats.map(|seat| seat.world)) {
            *players.entry(world).or_default() += 1;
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
        // Not those that are opened in this step.
        let end = WorldId(self.shared.next.load(Ordering::Relaxed));
        let mut next = self.open.keys().next().copied();
        while let Some(id) = next.filter(|id| *id < end) {
            self.run_world(id, elapsed);
            let after = (Bound::Excluded(id), Bound::Unbounded);
            next = self.open.range(after).next().map(|(id, _)| *id);
        }
        // Places also become free as time goes by.
        if self.is_changed || !self.seats.is_empty() {
            self.is_changed = false;
            let list = self.list().into();
            *self.shared.directory.lock().expect("no panic while held") = list;
        }
    }

    fn run_world(&mut self, id: WorldId, elapsed: Duration) {
        let Some(open) = self.open.get_mut(&id) else {
            return;
        };
        let before = open.tick();
        let ended = catch_unwind(AssertUnwindSafe(|| open.app.advance(elapsed)));
        let Ok(ended) = ended else {
            log::error!(world = id.0, kind = open.kind, "a world has panicked");
            // What it has asked for in this step does not count. So nothing has left it since
            // it took in those who are `Coming`, and they can go back.
            self.close(id, "the world has stopped because of an error");
            return;
        };
        let has_run = open.tick() > before && open.owed.is_empty();
        while let Some(open) = self.open.get(&id)
            && let Ok(request) = open.requests.try_recv()
        {
            self.is_changed = true;
            self.answer(id, request);
        }
        if has_run && !self.seats.is_empty() {
            // It knows who has left. If it did not hand anything over, there is nothing.
            let seats = self.seats.iter_mut();
            let seats = seats.filter(|(_, seat)| seat.world == id && seat.luggage.is_none());
            let mut back = Vec::new();
            for (&player, seat) in seats {
                seat.luggage = Some(Bytes::new());
                back.push(player);
            }
            back.into_iter().for_each(|player| self.come_back(player));
        }
        if ended.is_some() {
            self.close(id, "the world has closed");
        }
    }

    fn answer(&mut self, id: WorldId, request: Request) {
        match request {
            Request::Open(new, kind) => {
                if let Err(error) = self.open_as(new, kind) {
                    log::error!(%error, kind, "a world could not be opened");
                }
            }
            Request::Travel(client, to) => {
                let is_free = |world: &WorldStatus| world.id == to && !world.is_full();
                let is_free = to != id && self.list().iter().any(is_free);
                let session = self.sessions.get_mut(&client);
                let Some(session) = session.filter(|session| session.world == id) else {
                    return;
                };
                if let Stage::Leaving(_) = session.stage {
                    return;
                }
                let event = if is_free {
                    session.stage = Stage::Leaving(to);
                    ServerEvent::Leaving(client)
                } else {
                    ServerEvent::Refused(client, to)
                };
                self.hand_over(client, id, Event::Other(event));
            }
            Request::Luggage(client, luggage) => {
                if let Some(&Session {
                    world,
                    stage: Stage::Leaving(to),
                    ..
                }) = self.sessions.get(&client)
                    && world == id
                {
                    // If the other has closed in the meantime, it comes back.
                    let to = if self.open.contains_key(&to) { to } else { id };
                    return self.move_to(client, to, luggage);
                }
                let mut seats = self.seats.iter_mut();
                if let Some((&player, seat)) = seats.find(|(_, seat)| seat.left == client) {
                    seat.luggage = Some(luggage);
                    self.come_back(player);
                }
            }
            Request::Accepted(client) => {
                if let Some(session) = self.sessions.get_mut(&client)
                    && session.world == id
                    && matches!(session.stage, Stage::Coming { .. })
                {
                    session.stage = Stage::Here;
                }
            }
        }
    }

    /// The world that it leaves has let it go.
    fn move_to(&mut self, client: ClientId, to: WorldId, luggage: Bytes) {
        let session = self.sessions.get_mut(&client);
        let (Some(session), Some(outbox)) = (session, self.link.outbox(client)) else {
            return;
        };
        let from = session.world;
        session.world = to;
        session.epoch = session.epoch.wrapping_add(1);
        session.unconfirmed += 1;
        session.stage = Stage::Coming {
            from: Some(from),
            luggage: luggage.clone(),
        };
        let outbox = Outbox {
            epoch: session.epoch,
            ..outbox.clone()
        };
        // Behind everything from the last world, and before anything from the next.
        if outbox.messages.try_send(Bytes::new()).is_err() {
            self.link.disconnect(client, "the client does not keep up");
        }
        let joined = Event::Joined(client, session.player, outbox, luggage);
        self.hand_over(client, to, joined);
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
        while let Some(event) = self.link.receive_marked() {
            match event {
                ServerEvent::Joined(client, player, _) => self.enter(client, player),
                ServerEvent::Left(client, _) => self.leave(client, event),
                ServerEvent::Message(client, ref bytes) => {
                    if let Some(session) = self.sessions.get_mut(&client) {
                        if bytes.is_empty() {
                            session.unconfirmed = session.unconfirmed.saturating_sub(1);
                        } else if session.unconfirmed == 0 {
                            let world = session.world;
                            self.hand_over(client, world, Event::Other(event));
                        }
                    } else if let Some(back) = self.back(client) {
                        back.messages.push(bytes.clone());
                        if back.messages.len() > EARLY_MESSAGES {
                            self.link.disconnect(client, "too many messages");
                        }
                    }
                }
                ServerEvent::Datagram(client, _) => {
                    if let Some(world) = self.sessions.get(&client).map(|s| s.world) {
                        self.hand_over(client, world, Event::Other(event));
                    }
                }
                ServerEvent::Leaving(_) | ServerEvent::Refused(..) => {}
            }
        }
    }

    /// Someone who waits for what they had.
    fn back(&mut self, client: ClientId) -> Option<&mut Back> {
        let back = self
            .seats
            .values_mut()
            .filter_map(|seat| seat.back.as_mut());
        back.into_iter().find(|back| back.client == client)
    }

    fn enter(&mut self, client: ClientId, player: PlayerId) {
        self.is_changed = true;
        let now = Instant::now();
        self.seats.retain(|_, seat| seat.is_kept(now));
        if let Some(seat) = self.seats.get_mut(&player) {
            seat.back = Some(Back {
                client,
                messages: Vec::new(),
            });
            return self.come_back(player);
        }
        let worlds = self.list();
        let chosen = (self.entry)(player, &worlds);
        let is_free = |world: &&WorldStatus| Some(world.id) == chosen && !world.is_full();
        match worlds.iter().find(is_free) {
            Some(world) => self.take_in(client, player, world.id, Bytes::new()),
            None => self.link.disconnect(client, "there is no place left"),
        }
    }

    /// Lets a player in again, once both they and what they had are here.
    fn come_back(&mut self, player: PlayerId) {
        let Entry::Occupied(entry) = self.seats.entry(player) else {
            return;
        };
        if entry.get().back.is_none() || entry.get().luggage.is_none() {
            return;
        }
        let seat = entry.remove();
        let (Some(back), Some(luggage)) = (seat.back, seat.luggage) else {
            return;
        };
        self.take_in(back.client, player, seat.world, luggage);
        for message in back.messages {
            let message = ServerEvent::Message(back.client, message);
            self.hand_over(back.client, seat.world, Event::Other(message));
        }
    }

    /// The first world of a connection.
    fn take_in(&mut self, client: ClientId, player: PlayerId, world: WorldId, luggage: Bytes) {
        let Some(outbox) = self.link.outbox(client).cloned() else {
            return;
        };
        let session = Session {
            player,
            world,
            epoch: 0,
            unconfirmed: 0,
            stage: Stage::Coming {
                from: None,
                luggage: Bytes::new(),
            },
        };
        self.sessions.insert(client, session);
        let joined = Event::Joined(client, player, outbox, luggage);
        self.hand_over(client, world, joined);
    }

    fn leave(&mut self, client: ClientId, event: ServerEvent) {
        self.is_changed = true;
        let Some(session) = self.sessions.remove(&client) else {
            // It may have waited to come back.
            let mut seats = self.seats.values_mut();
            let is_it = |seat: &&mut Seat| seat.back.as_ref().is_some_and(|b| b.client == client);
            if let Some(seat) = seats.find(is_it) {
                seat.back = None;
            }
            return;
        };
        let seat = Seat {
            world: session.world,
            until: Instant::now() + self.keep,
            left: client,
            luggage: None,
            back: None,
        };
        self.seats.insert(session.player, seat);
        self.hand_over(client, session.world, Event::Other(event));
    }

    fn hand_over(&mut self, client: ClientId, world: WorldId, event: Event) {
        let Some(open) = self.open.get_mut(&world) else {
            return;
        };
        let event = if open.owed.is_empty() {
            match open.inbox.try_send(event) {
                Err(TrySendError::Full(event)) => event,
                _ => return,
            }
        } else {
            event
        };
        match event {
            // The next one replaces it.
            Event::Other(ServerEvent::Datagram(..)) => {}
            // Messages must not get lost, and there can be any number of them.
            Event::Other(ServerEvent::Message(..)) => {
                self.link.disconnect(client, "the world does not keep up");
            }
            event => open.owed.push_back(event),
        }
    }
}
