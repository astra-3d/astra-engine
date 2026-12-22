//! Many worlds behind one [`Host`](crate::Host).
//!
//! All connections arrive here, and each world gets a [`ServerLink`] with its own players.
//! So a world does not know that there are others, and its gems need nothing for that.

use std::cmp::Reverse;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};
use std::num::NonZero;
use std::ops::Bound;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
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

impl WorldId {
    /// For logs, and to recognise it later. It is never used again.
    pub fn number(self) -> u64 {
        self.0
    }
}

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
    /// True for a border.
    Travel(ClientId, WorldId, bool),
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

type Build = dyn Fn() -> App + Send + Sync;

struct Kind {
    places: usize,
    build: Arc<Build>,
}

/// A world with its clock.
struct Loaded {
    app: App,
    /// Until when its time has gone on.
    last: Instant,
}

struct Open {
    /// None while a thread has it.
    world: Option<Box<Loaded>>,
    kind: &'static str,
    places: usize,
    /// None until it has started.
    delta: Option<Duration>,
    inbox: Sender<Event>,
    /// What came while the inbox was full and must not get lost.
    owed: VecDeque<Event>,
    requests: mpsc::Receiver<Request>,
    /// How often it has been run.
    runs: u64,
    /// In the run that goes on, it finds everything that came before.
    is_told: bool,
    /// It is closed as soon as it is back, and why.
    closing: Option<String>,
}

/// How far a world goes on.
#[derive(Clone, Copy)]
enum Beat {
    /// Until now. The time counts from this moment.
    Clock(Instant),
    /// By this much, until this time.
    Step(Duration, Duration),
}

/// Something to do with a world, on any thread. The world itself is passed along, so only one
/// thread can have it.
enum Job {
    Start(WorldId, Arc<Build>, Box<ServerLink>),
    Run(WorldId, Box<Loaded>, Beat),
    Drop(WorldId, Box<Loaded>),
}

/// How it went.
struct Done {
    id: WorldId,
    world: Option<Box<Loaded>>,
    outcome: Outcome,
}

enum Outcome {
    Good,
    HasTicked,
    HasExited,
    /// The world is gone.
    Panicked,
    Broken(String),
}

fn work(job: Job) -> Option<Done> {
    match job {
        Job::Start(id, build, link) => {
            let start = || {
                let mut app = build();
                app.insert_resource(id).insert_resource(*link);
                app.run_ticks(0).map(|_| app)
            };
            let (world, outcome) = match catch_unwind(AssertUnwindSafe(start)) {
                Ok(Ok(app)) => {
                    let last = Instant::now();
                    (Some(Box::new(Loaded { app, last })), Outcome::Good)
                }
                Ok(Err(errors)) => (None, Outcome::Broken(errors.to_string())),
                Err(_) => (None, Outcome::Broken("it panicked".into())),
            };
            Some(Done { id, world, outcome })
        }
        Job::Run(id, mut world, beat) => {
            let tick = |world: &Loaded| world.app.world().resource::<TickTime>().tick;
            let before = tick(&world);
            let now = Instant::now();
            let (elapsed, time) = match beat {
                Beat::Clock(start) => (now - world.last, now - start),
                Beat::Step(elapsed, time) => (elapsed, time),
            };
            // A rule could have removed it.
            if let Some(mut link) = world.app.world_mut().get_resource_mut::<ServerLink>() {
                link.time = time;
            }
            world.last = now;
            let ended = catch_unwind(AssertUnwindSafe(|| world.app.advance(elapsed)));
            let Ok(ended) = ended else {
                work(Job::Drop(id, world));
                return Some(Done {
                    id,
                    world: None,
                    outcome: Outcome::Panicked,
                });
            };
            let outcome = match ended {
                Some(_) => Outcome::HasExited,
                None if tick(&world) > before => Outcome::HasTicked,
                None => Outcome::Good,
            };
            let world = Some(world);
            Some(Done { id, world, outcome })
        }
        Job::Drop(id, world) => {
            // After a panic, what is in it can be broken in any way.
            if catch_unwind(AssertUnwindSafe(|| drop(world))).is_err() {
                log::error!(world = id.0, "a world panicked while it was cleared away");
            }
            None
        }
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
    Leaving {
        to: WorldId,
        /// Over a border, what the client says in the meantime waits for the next world.
        held: Option<Held>,
    },
    /// Its world has not taken it in yet. If that never happens, it goes back.
    Coming {
        from: Option<WorldId>,
        luggage: Bytes,
    },
}

#[derive(Default)]
struct Held {
    messages: Vec<ServerEvent>,
    datagrams: VecDeque<ServerEvent>,
}

/// More messages than any client of ours says while a world runs a tick or two.
const HELD_MESSAGES: usize = 1024;
/// Of the datagrams, only the latest.
const HELD_DATAGRAMS: usize = 16;

/// The place of a player whose connection has ended.
struct Seat {
    world: WorldId,
    until: Instant,
    left: ClientId,
    /// How often the world had been run when it was told.
    since: u64,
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
    threads: usize,
    /// The way to those threads, while they run.
    jobs: Option<mpsc::Sender<Job>>,
    /// When each world is due.
    due: BinaryHeap<Reverse<(Instant, WorldId)>>,
    start: Instant,
    /// With [`step`](Self::step), the time that has passed.
    time: Duration,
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
            threads: std::thread::available_parallelism().map_or(4, NonZero::get),
            jobs: None,
            due: BinaryHeap::new(),
            start: Instant::now(),
            time: Duration::ZERO,
        }
    }

    /// Says how a kind of world is built, and how many players it takes.
    pub fn kind(
        &mut self,
        name: &'static str,
        places: usize,
        build: impl Fn() -> App + Send + Sync + 'static,
    ) -> &mut Self {
        let build = Arc::new(build);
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

    /// On how many threads [`run`](Self::run) runs the worlds. Usually as many as there are
    /// cores. A world that is slow only holds up its own thread.
    pub fn threads(&mut self, threads: usize) -> &mut Self {
        self.threads = threads.max(1);
        self
    }

    /// How many worlds can be open at once, so that a mistake in a rule cannot fill the
    /// memory. Usually 1,000.
    pub fn most(&mut self, worlds: usize) -> &mut Self {
        self.most = worlds;
        self
    }

    /// Opens a world of this kind, and runs its [`Startup`]. This waits until it has started;
    /// [`ServerLink::open`] does not.
    ///
    /// # Errors
    ///
    /// If it cannot be opened. The others go on.
    pub fn open(&mut self, kind: &'static str) -> Result<WorldId, OpenError> {
        let id = self.shared.name();
        let job = self.prepare(id, kind)?;
        let done = work(job).expect("this job has a result");
        self.has_started(done).map(|()| id)
    }

    /// From now on there are places in it, and what is sent there waits.
    fn prepare(&mut self, id: WorldId, kind: &'static str) -> Result<Job, OpenError> {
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
        let open = Open {
            world: None,
            kind,
            places,
            delta: None,
            inbox,
            owed: VecDeque::new(),
            requests,
            runs: 0,
            is_told: false,
            closing: None,
        };
        let link = Box::new(ServerLink::in_hub(events, hub));
        let job = Job::Start(id, build.clone(), link);
        self.open.insert(id, open);
        self.is_changed = true;
        Ok(job)
    }

    fn has_started(&mut self, done: Done) -> Result<(), OpenError> {
        let Done { id, world, outcome } = done;
        let delta = |world: &Loaded| world.app.world().resource::<TickTime>().delta;
        let delta = world.as_deref().map(delta);
        let error = match outcome {
            Outcome::Broken(reason) => Some(OpenError::Broken(reason)),
            _ if self
                .open
                .values()
                .any(|o| o.delta.is_some() && o.delta != delta) =>
            {
                Some(OpenError::TickRate)
            }
            _ => None,
        };
        if let Some(open) = self.open.get_mut(&id) {
            (open.world, open.delta) = (world, delta);
            if error.is_none() {
                log::info!(world = id.0, kind = open.kind, "a world is open");
            }
        }
        if let Some(error) = error {
            self.remove(id, "the world could not be opened");
            return Err(error);
        }
        self.is_back(id);
        Ok(())
    }

    /// Plans its next run, or closes it if that was asked for while it was away.
    fn is_back(&mut self, id: WorldId) {
        let Some(open) = self.open.get_mut(&id) else {
            return;
        };
        if let Some(reason) = open.closing.take() {
            self.remove(id, &reason);
        } else if let Some(world) = open.world.as_ref().filter(|_| self.jobs.is_some()) {
            let due = world.last + world.app.until_next_tick();
            self.due.push(Reverse((due, id)));
        }
    }

    /// Closes a world, at the end of its tick if it is in one. Its players are disconnected
    /// and told why. False if it is not open.
    pub fn close(&mut self, id: WorldId, reason: &str) -> bool {
        let Some(open) = self.open.get_mut(&id).filter(|open| open.closing.is_none()) else {
            return false;
        };
        if open.world.is_some() {
            self.remove(id, reason);
        } else {
            // It may be letting someone go at this moment.
            open.closing = Some(reason.into());
            self.is_changed = true;
        }
        true
    }

    /// Closes all worlds, for example when a [`StopSignal`](crate::StopSignal) says so. After
    /// that, [`run`](Self::run) returns.
    pub fn close_all(&mut self, reason: &str) {
        let all: Vec<_> = self.open.keys().copied().collect();
        for id in all {
            self.close(id, reason);
        }
    }

    fn remove(&mut self, id: WorldId, reason: &str) {
        let Some(open) = self.open.remove(&id) else {
            return;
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
                    since: 0,
                    luggage: Some(luggage),
                    back: None,
                };
                seats.insert(session.player, seat);
            }
        }
        self.is_changed = true;
        if let Some(world) = open.world {
            let job = Job::Drop(id, world);
            // Large worlds take a while.
            match &self.jobs {
                Some(jobs) => drop(jobs.send(job)),
                None => drop(work(job)),
            }
        }
    }

    /// The worlds that are open, the oldest first.
    pub fn list(&self) -> Vec<WorldStatus> {
        let now = Instant::now();
        let seats = self.seats.values().filter(|seat| seat.is_kept(now));
        // Someone on the way takes a place at both ends.
        let taken = self.sessions.values().flat_map(|session| {
            let other = match session.stage {
                Stage::Here => None,
                Stage::Leaving { to, .. } => Some(to),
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
        let open = self.open.iter();
        open.filter(|(_, open)| open.closing.is_none())
            .map(status)
            .collect()
    }

    /// What is in a world, for tests and tools. While [`run`](Self::run) goes on, None if the
    /// world is in a tick.
    pub fn app(&mut self, id: WorldId) -> Option<&mut App> {
        let open = self.open.get_mut(&id)?;
        open.world.as_mut().map(|world| &mut world.app)
    }

    /// Runs in real time until no world is open, on several [`threads`](Self::threads). So no
    /// world can have data that must stay on one thread. `manage` is called again and again,
    /// to open and close worlds, and should be quick: everything waits for it.
    ///
    /// A world that has panicked is not opened again by itself: if a player can cause it,
    /// they could do so for ever.
    ///
    /// # Panics
    ///
    /// If `manage` or the choice of the [`entry`](Self::entry) panics, or the system has no
    /// threads left.
    pub fn run(&mut self, manage: impl FnMut(&mut Self)) {
        let (jobs, queue) = mpsc::channel();
        let queue = Mutex::new(queue);
        let (sender, results) = mpsc::channel();
        self.jobs = Some(jobs);
        self.due.clear();
        let now = Instant::now();
        for (&id, open) in &mut self.open {
            if let Some(world) = &mut open.world {
                world.last = now;
                self.due.push(Reverse((now, id)));
            }
        }
        let result = std::thread::scope(|scope| {
            for i in 0..self.threads {
                let (queue, sender) = (&queue, sender.clone());
                let next = || queue.lock().expect("no panic while held").recv();
                let run = move || {
                    while let Ok(job) = next() {
                        if let Some(done) = work(job) {
                            let _ = sender.send(done);
                        }
                    }
                };
                let thread = std::thread::Builder::new().name(format!("worlds {i}"));
                thread
                    .spawn_scoped(scope, run)
                    .expect("there are threads left");
            }
            let result = catch_unwind(AssertUnwindSafe(|| self.supervise(&results, manage)));
            // The threads end when nobody can give them anything.
            self.jobs = None;
            result
        });
        if let Err(panic) = result {
            resume_unwind(panic);
        }
    }

    fn supervise(&mut self, results: &mpsc::Receiver<Done>, mut manage: impl FnMut(&mut Self)) {
        /// The directory does not have to be newer than this.
        const REFRESH: Duration = Duration::from_millis(20);
        let mut refreshed = Instant::now();
        loop {
            manage(self);
            if self.open.is_empty() {
                return;
            }
            self.route();
            let now = Instant::now();
            while let Some(&Reverse((due, id))) = self.due.peek()
                && due <= now
            {
                self.due.pop();
                if let (Some(job), Some(jobs)) =
                    (self.next_run(id, Beat::Clock(self.start)), &self.jobs)
                {
                    let _ = jobs.send(job);
                }
            }
            if now - refreshed >= REFRESH {
                refreshed = now;
                self.refresh();
            }
            let next = self.due.peek().map(|Reverse((due, _))| *due - now);
            let wait = next.map_or(REFRESH, |next| next.min(REFRESH));
            let mut done = results.recv_timeout(wait).ok();
            while let Some(one) = done {
                self.finish(one);
                done = results.try_recv().ok();
            }
        }
    }

    fn next_run(&mut self, id: WorldId, beat: Beat) -> Option<Job> {
        let open = self.open.get_mut(&id)?;
        let world = open.world.take()?;
        open.runs += 1;
        open.is_told = open.owed.is_empty();
        Some(Job::Run(id, world, beat))
    }

    /// Hands out what has arrived and runs the ticks that are due after `elapsed` real time,
    /// one world after the other. For tests and programs with a loop of their own.
    pub fn step(&mut self, elapsed: Duration) {
        self.time += elapsed;
        self.route();
        // Not those that are opened in this step.
        let end = WorldId(self.shared.next.load(Ordering::Relaxed));
        let mut next = self.open.keys().next().copied();
        while let Some(id) = next.filter(|id| *id < end) {
            let job = self.next_run(id, Beat::Step(elapsed, self.time));
            if let Some(done) = job.and_then(work) {
                self.finish(done);
            }
            let after = (Bound::Excluded(id), Bound::Unbounded);
            next = self.open.range(after).next().map(|(id, _)| *id);
        }
        self.refresh();
    }

    fn refresh(&mut self) {
        // Places also become free as time goes by.
        if self.is_changed || !self.seats.is_empty() {
            self.is_changed = false;
            let list = self.list().into();
            *self.shared.directory.lock().expect("no panic while held") = list;
        }
    }

    /// Takes a world back.
    fn finish(&mut self, done: Done) {
        let Done { id, world, outcome } = done;
        let Some(open) = self.open.get_mut(&id) else {
            return;
        };
        if open.runs == 0 {
            let kind = open.kind;
            if let Err(error) = self.has_started(Done { id, world, outcome }) {
                log::error!(%error, kind, "a world could not be opened");
            }
            return;
        }
        open.world = world;
        if let Outcome::Panicked = outcome {
            log::error!(world = id.0, kind = open.kind, "a world has panicked");
            // What it has asked for in this run does not count. So nothing has left it since
            // it took in those who are `Coming`, and they can go back.
            return self.remove(id, "the world has stopped because of an error");
        }
        let (runs, is_told) = (open.runs, open.is_told);
        while let Some(open) = self.open.get(&id)
            && let Ok(request) = open.requests.try_recv()
        {
            self.is_changed = true;
            self.answer(id, request);
        }
        if is_told && matches!(outcome, Outcome::HasTicked) && !self.seats.is_empty() {
            // It knows who had left before this run. If it did not hand anything over, there
            // is nothing.
            let seats = self.seats.iter_mut().filter(|(_, seat)| {
                seat.world == id && seat.luggage.is_none() && seat.since < runs
            });
            let mut back = Vec::new();
            for (&player, seat) in seats {
                seat.luggage = Some(Bytes::new());
                back.push(player);
            }
            back.into_iter().for_each(|player| self.come_back(player));
        }
        if let Outcome::HasExited = outcome {
            self.remove(id, "the world has closed");
        } else {
            self.is_back(id);
        }
    }

    fn answer(&mut self, id: WorldId, request: Request) {
        match request {
            Request::Open(new, kind) => match self.prepare(new, kind) {
                Ok(job) => match &self.jobs {
                    Some(jobs) => drop(jobs.send(job)),
                    None => work(job).into_iter().for_each(|done| self.finish(done)),
                },
                Err(error) => log::error!(%error, kind, "a world could not be opened"),
            },
            Request::Travel(client, to, crosses) => {
                let is_free = |world: &WorldStatus| world.id == to && (crosses || !world.is_full());
                let is_free = to != id && self.list().iter().any(is_free);
                let session = self.sessions.get_mut(&client);
                let Some(session) = session.filter(|session| session.world == id) else {
                    return;
                };
                if let Stage::Leaving { .. } = session.stage {
                    return;
                }
                let event = if is_free {
                    let held = crosses.then(Held::default);
                    session.stage = Stage::Leaving { to, held };
                    ServerEvent::Leaving(client, crosses)
                } else {
                    ServerEvent::Refused(client, to)
                };
                self.hand_over(client, id, Event::Other(event));
            }
            Request::Luggage(client, luggage) => {
                if let Some(Session {
                    world,
                    stage: Stage::Leaving { to, .. },
                    ..
                }) = self.sessions.get(&client)
                    && *world == id
                {
                    // If the other has closed in the meantime, it comes back.
                    let to = if self.open.contains_key(to) { *to } else { id };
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
        let coming = Stage::Coming {
            from: Some(from),
            luggage: luggage.clone(),
        };
        let held = match std::mem::replace(&mut session.stage, coming) {
            Stage::Leaving { held, .. } => held,
            _ => None,
        };
        if held.is_none() {
            session.epoch = session.epoch.wrapping_add(1);
            session.unconfirmed += 1;
        }
        let outbox = Outbox {
            epoch: session.epoch,
            ..outbox.clone()
        };
        // Behind everything from the last world, and before anything from the next.
        if held.is_none() && outbox.messages.try_send(Bytes::new()).is_err() {
            self.link.disconnect(client, "the client does not keep up");
        }
        let joined = Event::Joined(client, session.player, outbox, luggage);
        self.hand_over(client, to, joined);
        let held = held.unwrap_or_default();
        for event in held.messages.into_iter().chain(held.datagrams) {
            self.hand_over(client, to, Event::Other(event));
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
        while let Some(event) = self.link.receive_marked() {
            match event {
                ServerEvent::Joined(client, player, _) => self.enter(client, player),
                ServerEvent::Left(client, _) => self.leave(client, event),
                ServerEvent::Message(client, ref bytes) => {
                    if let Some(session) = self.sessions.get_mut(&client) {
                        if bytes.is_empty() {
                            session.unconfirmed = session.unconfirmed.saturating_sub(1);
                        } else if let Stage::Leaving {
                            held: Some(held), ..
                        } = &mut session.stage
                            && session.unconfirmed == 0
                        {
                            held.messages.push(event);
                            if held.messages.len() > HELD_MESSAGES {
                                self.link.disconnect(client, "too many messages");
                            }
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
                ServerEvent::Datagram(client, ref bytes) => {
                    if let Some(session) = self.sessions.get_mut(&client) {
                        let world = session.world;
                        if let Stage::Leaving {
                            held: Some(held), ..
                        } = &mut session.stage
                        {
                            // It can come twice without harm, so both worlds get it.
                            if held.datagrams.len() == HELD_DATAGRAMS {
                                held.datagrams.pop_front();
                            }
                            let copy = ServerEvent::Datagram(client, bytes.clone());
                            held.datagrams.push_back(copy);
                        }
                        self.hand_over(client, world, Event::Other(event));
                    }
                }
                ServerEvent::Leaving(..) | ServerEvent::Refused(..) => {}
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
            since: self.open.get(&session.world).map_or(0, |open| open.runs),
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
