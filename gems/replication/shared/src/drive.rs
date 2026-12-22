//! Characters that a player moves directly.
//!
//! The client does not wait for the server: it takes the same steps itself, a little ahead.
//! When the state of the server for an earlier tick arrives, it starts again from there and
//! repeats its own inputs since then. If both agree, nothing can be seen of that. If not, the
//! server is right.

use std::collections::VecDeque;

use ae_gem_net::{ClientId, ClientLink};
use astra_engine::app::TickPace;
use astra_engine::ecs::component::{ComponentId, Mutable};
use astra_engine::ecs::system::{ReadOnlySystemParam, StaticSystemParam, SystemParamItem};
use astra_engine::ecs::world::EntityRef;
use astra_engine::prelude::*;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::track::Track;
use crate::wire::{Damaged, Read, Reader, write_number};

/// Where something is that a player moves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Body {
    /// The place.
    pub position: Position,
    /// The direction.
    pub rotation: Quat,
}

impl Body {
    fn is_finite(&self) -> bool {
        self.position.local.is_finite() && self.rotation.is_finite()
    }
}

/// How something moves that a player controls. The component holds what the next step depends
/// on besides the [`Body`], such as the speed of a fall.
///
/// Server and client run the same code. The client also runs it again for ticks that have
/// passed, so a step must depend on nothing but what it is given. It cannot change anything
/// else: `World` can only be read.
///
/// ```
/// use ae_gem_replication::{Body, Drive};
/// use astra_engine::prelude::*;
/// use serde::{Deserialize, Serialize};
///
/// #[derive(Component, Clone, Default, Serialize, Deserialize)]
/// struct Walker {
///     fall: f32,
/// }
///
/// #[derive(Clone, Default, Serialize, Deserialize)]
/// struct Keys {
///     way: Vec2Bytes,
///     jump: bool,
/// }
///
/// /// Whole numbers cannot be endless or not a number.
/// type Vec2Bytes = [i8; 2];
///
/// impl Drive for Walker {
///     type Input = Keys;
///     type World = ();
///
///     fn check(input: Keys) -> Keys {
///         input
///     }
///
///     fn held(input: &Keys) -> Keys {
///         Keys { jump: false, ..input.clone() }
///     }
///
///     fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
///         let way = Vec3::from([input.way[0].into(), 0.0, input.way[1].into()]) / 127.0;
///         // However it was sent, nobody walks faster than this.
///         let mut way = way.clamp_length_max(1.0) * 5.0;
///         let height = body.position.local.y;
///         self.fall = if height > 0.0 { self.fall - 9.81 * seconds } else { 0.0 };
///         if input.jump && height <= 0.0 {
///             self.fall = 4.0;
///         }
///         way.y = self.fall;
///         body.position = body.position + way * seconds;
///         body.position.local.y = body.position.local.y.max(0.0);
///     }
/// }
/// ```
pub trait Drive:
    Component<Mutability = Mutable> + Clone + Default + Serialize + DeserializeOwned
{
    /// What the player does in one tick. Keep it small: each is sent four times.
    type Input: Clone + Default + Serialize + DeserializeOwned + Send + Sync + 'static;

    /// What a step looks at besides, such as the height of the land. Queries in it must not
    /// contain what drives, for example with `Without<Self>`.
    type World: ReadOnlySystemParam + 'static;

    /// Makes an input safe. A client can send anything that the type can hold, also numbers
    /// that are endless or not numbers.
    fn check(input: Self::Input) -> Self::Input;

    /// What goes on when no new input is there: a key stays pressed, but a jump is over.
    fn held(input: &Self::Input) -> Self::Input;

    /// Moves it for one tick.
    fn step(
        &mut self,
        body: &mut Body,
        input: &Self::Input,
        world: &SystemParamItem<Self::World>,
        seconds: f32,
    );
}

/// On a server, the client that moves this entity. It has to have a component that is a
/// [`Drive`], and a client moves one entity at a time. Only the server decides this.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrivenBy(pub ClientId);

/// On a client, the entity that it moves.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct Driven;

/// The most copies of inputs in a datagram. More are not from a client of ours.
const MOST_COPIES: u8 = 8;
/// So many are sent, in case that some datagrams get lost.
const COPIES: usize = 4;
/// Bytes of an input. Together with a confirmation, eight of them fit in every datagram.
const MAX_INPUT: usize = 96;
/// Bytes of the state of a component. It has to fit in front of every first datagram.
const MAX_STATE: usize = 256;

/// How long an input is repeated when no other comes, and how early one may come.
const HOLD_SECONDS: f32 = 0.25;
const EARLY_SECONDS: f32 = 0.5;

/// One type that drives.
pub struct DriveKind {
    pub name: &'static str,
    pub version: u32,
    pub component: ComponentId,
    /// On the server: takes in inputs of a client for an entity. The number leads from the
    /// ticks here to those of the client.
    pub read_inputs: fn(&mut World, Entity, ClientId, i64, &mut Reader) -> Read<()>,
    /// For another world: the state and the inputs that wait, with ticks of the client.
    pub pack: fn(EntityRef, i64) -> Option<Vec<u8>>,
    pub unpack: Unpack,
    /// On the server: the state after this tick, exactly.
    pub write_state: fn(EntityRef, &mut Vec<u8>),
    /// On a client: takes in a state. Without an entity it is only read.
    pub read_state: fn(&mut World, Option<Entity>, u32, &mut Reader) -> Read<()>,
    /// On a client: writes the latest inputs, if it moves something of this type.
    pub write_inputs: fn(&World, &mut Vec<u8>) -> bool,
}

pub fn kind<D: Drive>(name: &'static str, version: u32, component: ComponentId) -> DriveKind {
    DriveKind {
        name,
        version,
        component,
        read_inputs: read_inputs::<D>,
        pack: pack::<D>,
        unpack: unpack::<D>,
        write_state: write_state::<D>,
        read_state: read_state::<D>,
        write_inputs: write_inputs::<D>,
    }
}

fn ticks(seconds: f32, time: &TickTime) -> u32 {
    (seconds / time.delta.as_secs_f32()).ceil() as u32
}

/// Inputs that have arrived on the server, each for the tick that it is meant for.
#[derive(Component)]
pub struct Inputs<D: Drive> {
    client: ClientId,
    waiting: VecDeque<(u32, D::Input)>,
    last: D::Input,
    last_tick: u32,
    /// How many ticks before it was needed the newest one was there.
    margin: i8,
    /// It has just come over a border, and this was the last tick for which it was moved.
    /// Those since then are made up for.
    done: Option<u32>,
}

/// No input has come yet.
const UNKNOWN: i8 = i8::MIN;

/// So many ticks at most are made up for after a border.
pub const MOST_LATE: u32 = 4;

impl<D: Drive> Inputs<D> {
    /// What the player does in this tick.
    fn take(&mut self, now: u32, time: &TickTime) -> D::Input {
        let newest = self.waiting.back();
        let newest = newest.map_or(self.last_tick, |(tick, _)| *tick);
        if newest > 0 {
            let margin = i64::from(newest) - i64::from(now);
            self.margin = margin.clamp(-100, 100) as i8;
        }
        while self.waiting.front().is_some_and(|(tick, _)| *tick < now) {
            self.waiting.pop_front();
        }
        if self.waiting.front().is_some_and(|(tick, _)| *tick == now) {
            let (tick, input) = self.waiting.pop_front().expect("it is there");
            self.last_tick = tick;
            self.last = D::held(&input);
            return input;
        }
        if now - self.last_tick <= ticks(HOLD_SECONDS, time) {
            return self.last.clone();
        }
        D::Input::default()
    }

    fn new(client: ClientId) -> Self {
        Self {
            client,
            waiting: VecDeque::new(),
            last: D::Input::default(),
            last_tick: 0,
            margin: UNKNOWN,
            done: None,
        }
    }
}

fn read_inputs<D: Drive>(
    world: &mut World,
    entity: Entity,
    client: ClientId,
    offset: i64,
    from: &mut Reader,
) -> Read<()> {
    let time = *world.resource::<TickTime>();
    let now = time.tick as u32;
    let newest = u32::from_le_bytes(from.bytes()?);
    let count = from.byte()?;
    if count > MOST_COPIES {
        return Err(Damaged);
    }
    let Ok(mut entity) = world.get_entity_mut(entity) else {
        return Ok(());
    };
    if entity.get::<Inputs<D>>().is_none_or(|i| i.client != client) {
        entity.insert(Inputs::<D>::new(client));
    }
    let mut inputs = entity.get_mut::<Inputs<D>>().expect("it is there now");
    for i in 0..u32::from(count) {
        let input = from.value::<D::Input>()?;
        let tick = newest.checked_sub(i).ok_or(Damaged)?;
        let tick = shifted(tick, -offset);
        // One for a tick that has passed is of no use, and there is only one step for each
        // tick. So nobody gets faster by sending more, or by holding some back.
        if tick < now || tick > now.saturating_add(ticks(EARLY_SECONDS, &time)) {
            continue;
        }
        let place = inputs
            .waiting
            .binary_search_by_key(&tick, |(tick, _)| *tick);
        // The first one counts, and copies are ignored.
        if let Err(place) = place {
            inputs.waiting.insert(place, (tick, D::check(input)));
        }
    }
    if !from.is_empty() {
        return Err(Damaged);
    }
    Ok(())
}

/// The number leads to the ticks of the client. Then by whom it is moved, and the last tick
/// for which it was.
type Unpack = fn(&mut EntityWorldMut, &[u8], i64, Option<(ClientId, u32)>) -> Read<()>;

/// The same tick, as another world counts it. Those before its first are all long ago.
pub fn shifted(tick: u32, offset: i64) -> u32 {
    (i64::from(tick) + offset).clamp(0, u32::MAX.into()) as u32
}

type Packed<D> = (
    D,
    Vec<(u32, <D as Drive>::Input)>,
    <D as Drive>::Input,
    u32,
    i8,
);

fn pack<D: Drive>(entity: EntityRef, offset: i64) -> Option<Vec<u8>> {
    let state = entity.get::<D>()?.clone();
    let packed: Packed<D> = match entity.get::<Inputs<D>>() {
        Some(inputs) => (
            state,
            inputs
                .waiting
                .iter()
                .map(|(tick, input)| (shifted(*tick, offset), input.clone()))
                .collect(),
            inputs.last.clone(),
            shifted(inputs.last_tick, offset),
            inputs.margin,
        ),
        None => (state, Vec::new(), D::Input::default(), 0, UNKNOWN),
    };
    Some(postcard::to_stdvec(&packed).expect("writing to memory does not fail"))
}

fn unpack<D: Drive>(
    entity: &mut EntityWorldMut,
    bytes: &[u8],
    offset: i64,
    driven: Option<(ClientId, u32)>,
) -> Read<()> {
    let (state, waiting, last, last_tick, margin) = Reader(bytes).value::<Packed<D>>()?;
    entity.insert(state);
    if let Some((client, done)) = driven {
        let waiting = waiting.into_iter();
        entity.insert(Inputs::<D> {
            client,
            waiting: waiting
                .map(|(tick, input)| (shifted(tick, -offset), input))
                .collect(),
            last,
            last_tick: shifted(last_tick, -offset),
            margin,
            done: Some(shifted(done, -offset)),
        });
    }
    Ok(())
}

/// What the server moves.
type Moving<D> = (
    Entity,
    &'static DrivenBy,
    &'static mut D,
    &'static mut Sector,
    &'static mut Transform,
    Option<&'static mut Inputs<D>>,
);

/// On the server: exactly one step per tick.
pub fn drive<D: Drive>(
    mut commands: Commands,
    time: Res<TickTime>,
    world: StaticSystemParam<D::World>,
    mut driven: Query<Moving<D>>,
) {
    let world = world.into_inner();
    let now = time.tick as u32;
    let seconds = time.delta.as_secs_f32();
    for (entity, by, mut state, mut sector, mut transform, inputs) in &mut driven {
        let mut inputs = inputs.filter(|inputs| inputs.client == by.0);
        let before = Body {
            position: Position {
                sector: *sector,
                local: transform.translation,
            },
            rotation: transform.rotation,
        };
        let mut body = before;
        let mut next = state.clone();
        let done = inputs.as_mut().and_then(|inputs| inputs.done.take());
        let first = done.map_or(now, |done| (done + 1).max(now.saturating_sub(MOST_LATE)));
        for tick in first..=now {
            let input = inputs.as_mut().map(|inputs| inputs.take(tick, &time));
            next.step(&mut body, &input.unwrap_or_default(), &world, seconds);
        }
        if !body.is_finite() {
            log::error!(?entity, "a step led nowhere, and is not taken");
            commands.entity(entity).insert(D::default());
            continue;
        }
        *state = next;
        sector.set_if_neq(body.position.sector);
        transform.set_if_neq(Transform {
            translation: body.position.local,
            rotation: body.rotation,
            scale: transform.scale,
        });
    }
}

fn write_state<D: Drive>(entity: EntityRef, bytes: &mut Vec<u8>) {
    let margin = entity
        .get::<Inputs<D>>()
        .map_or(UNKNOWN, |inputs| inputs.margin);
    bytes.push(margin as u8);
    let sector = entity.get::<Sector>().copied().unwrap_or_default();
    let transform = entity.get::<Transform>().copied().unwrap_or_default();
    bytes.extend(sector.x.to_le_bytes());
    bytes.extend(sector.z.to_le_bytes());
    let (place, turn) = (
        transform.translation.to_array(),
        transform.rotation.to_array(),
    );
    bytes.extend(place.iter().chain(&turn).flat_map(|v| v.to_le_bytes()));
    let start = bytes.len();
    let state = entity.get::<D>().expect("only called if it is there");
    postcard::to_io(state, &mut *bytes).expect("writing to memory does not fail");
    let size = bytes.len() - start;
    assert!(
        size <= MAX_STATE,
        "what drives has {size} bytes, and may have {MAX_STATE}"
    );
}

struct FromServer<D> {
    tick: u32,
    margin: i8,
    body: Body,
    state: D,
}

fn read_state<D: Drive>(
    world: &mut World,
    entity: Option<Entity>,
    tick: u32,
    from: &mut Reader,
) -> Read<()> {
    let margin = from.byte()? as i8;
    let x = i32::from_le_bytes(from.bytes()?);
    let sector = Sector::new(x, i32::from_le_bytes(from.bytes()?));
    let mut numbers = [0.0; 7];
    for number in &mut numbers {
        *number = f32::from_le_bytes(from.bytes()?);
    }
    let [x, y, z, turn @ ..] = numbers;
    let state = from.value::<D>()?;
    let body = Body {
        position: Position {
            sector,
            local: Vec3::new(x, y, z),
        },
        rotation: Quat::from_array(turn),
    };
    if !body.is_finite() {
        return Err(Damaged);
    }
    let Some(entity) = entity else { return Ok(()) };
    let transform = Transform {
        translation: body.position.local,
        rotation: body.rotation,
        ..Transform::IDENTITY
    };
    let mut target = world.entity_mut(entity);
    if !target.contains::<Driven>() {
        target.insert((Driven, state.clone()));
        target.remove::<Track>();
        if !target.contains::<Transform>() {
            target.insert((sector, transform));
        }
    }
    let mut pilot = world.resource_mut::<Pilot<D>>();
    if pilot.entity != Some(entity) {
        let input = std::mem::take(&mut pilot.input);
        *pilot = Pilot {
            input,
            entity: Some(entity),
            ..Pilot::default()
        };
    }
    pilot.news = Some(FromServer {
        tick,
        margin,
        body,
        state,
    });
    Ok(())
}

/// On a client: what the player does, and where that leads. Set [`input`](Self::input) in
/// every frame.
#[derive(Resource)]
pub struct Pilot<D: Drive> {
    /// What the player does now. After each tick it becomes [`Drive::held`] of itself, so
    /// something pressed between two ticks is not lost and counts once.
    pub input: D::Input,
    entity: Option<Entity>,
    news: Option<FromServer<D>>,
    /// The tick that the last step was for. It is ahead of the server.
    tick: u32,
    /// The tick of the last state from the server.
    confirmed: u32,
    /// By tick. Those since the last state from the server are repeated.
    history: VecDeque<(u32, D::Input)>,
    /// Where it really is, as far as is known here.
    body: Body,
    state: D,
    /// From there to where it is shown. A correction moves what is seen little by little.
    offset: Vec3,
    /// How many ticks early inputs should arrive, and do lately.
    wanted: f32,
    margin: f32,
    /// Until this tick, what the server says is about inputs from before a jump.
    settled_at: u32,
    last_correction: f32,
}

impl<D: Drive> Default for Pilot<D> {
    fn default() -> Self {
        Self {
            input: D::Input::default(),
            entity: None,
            news: None,
            tick: 0,
            confirmed: 0,
            history: VecDeque::new(),
            body: Body::default(),
            state: D::default(),
            offset: Vec3::ZERO,
            wanted: 2.0,
            margin: 2.0,
            settled_at: 0,
            last_correction: 0.0,
        }
    }
}

/// Corrections of more than this many metres are shown at once.
const SNAP: f32 = 5.0;
/// Seconds in which most of a smaller one is hidden.
const GLIDE: f32 = 0.1;
/// Without news for so long, it stands still.
const LOST_SECONDS: f32 = 1.0;

impl<D: Drive> Pilot<D> {
    /// The entity that this player moves.
    pub fn entity(&self) -> Option<Entity> {
        self.entity
    }

    /// Where it really is, without what hides corrections.
    pub fn body(&self) -> Body {
        self.body
    }

    /// Ticks from the last state of the server to now. So many are repeated for each.
    pub fn lead(&self) -> u32 {
        self.tick.saturating_sub(self.confirmed)
    }

    /// How far the last state of the server was from what was expected, in metres.
    pub fn last_correction(&self) -> f32 {
        self.last_correction
    }

    fn input_for(&self, tick: u32) -> D::Input {
        let place = self.history.binary_search_by_key(&tick, |(tick, _)| *tick);
        match place {
            Ok(i) => self.history[i].1.clone(),
            // As the server does it.
            Err(0) => D::Input::default(),
            Err(i) => D::held(&self.history[i - 1].1),
        }
    }

    /// Keeps as far ahead of the server that inputs arrive in time. Returns the speed at
    /// which time has to go on here.
    fn keep_pace(&mut self, news: &FromServer<D>, trip: u32) -> f32 {
        let is_new = self.confirmed == 0;
        if is_new || news.tick >= self.tick {
            self.tick = news.tick + trip + 2;
            self.settled_at = self.tick;
            self.margin = self.wanted;
            return 1.0;
        }
        if news.margin == UNKNOWN || news.tick <= self.settled_at {
            return 1.0;
        }
        let margin = f32::from(news.margin);
        if margin < 0.0 {
            // Late ones are lost, so it stays further ahead for a while.
            self.wanted = (self.wanted + 0.5).min(8.0);
        } else {
            self.wanted = (self.wanted - 0.002).max(2.0);
        }
        self.margin += (margin - self.margin) * 0.1;
        let missing = self.wanted - self.margin;
        if (self.wanted - margin).abs() > 6.0 {
            // Too far to get there slowly.
            let steps = (self.wanted - margin).round() as i64;
            let tick = i64::from(self.tick) + steps;
            self.tick = (tick.max(0) as u32).max(news.tick + 1);
            let tick = self.tick;
            self.history.retain(|(old, _)| *old <= tick);
            self.settled_at = self.tick;
            self.margin = self.wanted;
            return 1.0;
        }
        1.0 + (missing * 0.02).clamp(-0.05, 0.05)
    }
}

/// On a client: a step ahead, after a new start from what the server says.
pub fn predict<D: Drive>(
    time: Res<TickTime>,
    link: Res<ClientLink>,
    world: StaticSystemParam<D::World>,
    mut pilot: ResMut<Pilot<D>>,
    mut pace: ResMut<TickPace>,
    mut driven: Query<(&mut D, &mut Sector, &mut Transform), With<Driven>>,
) {
    let world = world.into_inner();
    let pilot = &mut *pilot;
    let Some(entity) = pilot.entity else { return };
    let Ok((mut state, mut sector, mut transform)) = driven.get_mut(entity) else {
        // It is gone, or someone else moves it.
        *pilot = Pilot::default();
        pace.0 = 1.0;
        return;
    };
    let seconds = time.delta.as_secs_f32();
    let limit = ticks(LOST_SECONDS, &time);
    if let Some(news) = pilot.news.take() {
        let is_first = pilot.confirmed == 0;
        let trip = link.round_trip().unwrap_or_default().as_secs_f32();
        pace.0 = pilot.keep_pace(&news, ticks(trip, &time).min(limit));
        let before = pilot.body;
        (pilot.confirmed, pilot.body, pilot.state) = (news.tick, news.body, news.state);
        for tick in news.tick + 1..=pilot.tick.min(news.tick + limit) {
            let input = pilot.input_for(tick);
            pilot.state.step(&mut pilot.body, &input, &world, seconds);
        }
        while pilot.history.len() > 1 && pilot.history[1].0 <= news.tick {
            pilot.history.pop_front();
        }
        let way = before.position - pilot.body.position;
        pilot.last_correction = if is_first { 0.0 } else { way.length() };
        pilot.offset += way;
        if is_first || pilot.offset.length() > SNAP {
            pilot.offset = Vec3::ZERO;
        }
    }
    if pilot.lead() >= limit {
        return;
    }
    pilot.tick += 1;
    let input = D::check(pilot.input.clone());
    pilot.input = D::held(&input);
    pilot.history.push_back((pilot.tick, input.clone()));
    let before = pilot.body;
    pilot.state.step(&mut pilot.body, &input, &world, seconds);
    if !pilot.body.is_finite() {
        pilot.body = before;
    }
    pilot.offset *= (-seconds / GLIDE).exp();
    let shown = pilot.body.position + pilot.offset;
    *state = pilot.state.clone();
    sector.set_if_neq(shown.sector);
    transform.set_if_neq(Transform {
        translation: shown.local,
        rotation: pilot.body.rotation,
        scale: transform.scale,
    });
}

fn write_inputs<D: Drive>(world: &World, bytes: &mut Vec<u8>) -> bool {
    let pilot = world.resource::<Pilot<D>>();
    let Some((newest, _)) = pilot.history.back().filter(|_| pilot.entity.is_some()) else {
        return false;
    };
    // Without gaps, because only the first tick is named.
    let latest = pilot.history.iter().rev().take(COPIES).zip(0..);
    let latest = latest.take_while(|((tick, _), i)| tick + i == *newest);
    let count = latest.clone().count();
    bytes.extend(newest.to_le_bytes());
    bytes.push(count as u8);
    for ((_, input), _) in latest {
        let start = bytes.len();
        postcard::to_io(input, &mut *bytes).expect("writing to memory does not fail");
        let size = bytes.len() - start;
        assert!(
            size <= MAX_INPUT,
            "an input has {size} bytes, and may have {MAX_INPUT}"
        );
    }
    true
}

/// Writes which type it is, counted from 1, and its inputs.
pub fn write_all_inputs(kinds: &[DriveKind], world: &World, bytes: &mut Vec<u8>) {
    let start = bytes.len();
    for (i, kind) in kinds.iter().enumerate() {
        write_number(bytes, i as u64 + 1);
        if (kind.write_inputs)(world, bytes) {
            return;
        }
        bytes.truncate(start);
    }
}
