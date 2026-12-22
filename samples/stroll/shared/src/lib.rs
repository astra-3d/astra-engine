//! The rules of a sample in which players walk, run into pillars and jump, and go through a
//! gate from a town to rooms with gold. The town consists of two regions, and nobody should
//! notice the border between them.

use ae_gem_net::{Protocol, ServerLink, WorldId, Worlds};
use ae_gem_replication::{
    Area, Body, Crossed, Drive, DrivenBy, Leaving, Map, Player, Preset, Presets, Refused, Region,
    Replicate, Replicated, ReplicationGem, ReplicationSet, Roams, Viewpoint,
};
use ae_gem_status::{StatusGem, StatusPage};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Raised when old clients can no longer play.
const VERSION: u32 = 3;

/// Metres per second.
const SPEED: f32 = 6.0;
const JUMP: f32 = 5.0;
const GRAVITY: f32 = 12.0;
/// Half the width of a character.
const WIDTH: f32 = 0.4;

/// Whoever comes so near to the middle of a gate goes through.
pub const GATE: f32 = 1.5;
/// Whoever comes so near to gold gets it.
const REACH: f32 = 1.2;
/// Pieces of gold in a new room.
const PIECES: usize = 6;
/// Where the two regions of the town meet, in metres to the east.
pub const BORDER: f32 = 21.0;
/// How far everyone sees, in metres.
const SIGHT: f32 = 250.0;
/// They walk to and fro in the town, over the border.
const VILLAGERS: u64 = 12;
/// The side of a pillar.
pub const PILLAR: f32 = 3.0;
/// The name in the certificate of the server.
pub const SERVER_NAME: &str = "stroll";
/// Where the server puts its certificate for clients on the same machine.
pub const CERTIFICATE: &str = "stroll-certificate.der";

/// What a world looks like. One entity in it has this, and clients get it before they walk.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Place {
    /// Where players enter.
    #[default]
    Town,
    /// Opened when someone goes through the gate, for up to four players.
    Room,
}

impl Place {
    /// Half the side of the square in which everyone walks.
    pub fn edge(self) -> f32 {
        match self {
            Self::Town => 60.0,
            Self::Room => 14.0,
        }
    }

    /// The middle of each pillar. Clients know them too, and so can walk around them without
    /// asking the server.
    pub fn pillars(self) -> impl Iterator<Item = [f32; 2]> {
        let (count, space) = match self {
            Self::Town => (3, 14.0),
            Self::Room => (1, 9.0),
        };
        let rows = (-count..=count).flat_map(move |x| (-count..=count).map(move |z| [x, z]));
        // A way through the middle.
        let rows = rows.filter(|[x, _]| *x != 0);
        rows.map(move |place| place.map(|n| n as f32 * space))
    }

    /// The middle of the gate to the other place.
    pub fn gate(self) -> Vec3 {
        Vec3::new(0.0, 0.0, -10.0)
    }
}

/// How much gold a character shows. What counts is the [`Purse`] of the player.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shown(pub u32);

/// Gold that lies around.
#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
#[require(Replicated, Transform)]
pub struct Gold;

/// What a player owns. It goes along from world to world.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Purse(pub u32);

/// A character that a player moves.
#[derive(Component, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Walker {
    /// Metres per second upwards.
    rise: f32,
}

/// What a player does in a tick. Whole numbers cannot be endless, so all of them are safe.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keys {
    way: [i8; 2],
    /// Counts once.
    pub jump: bool,
}

impl Keys {
    /// Walks in a direction in the world. At a length of 1 it is at full speed.
    pub fn walk(&mut self, x: f32, z: f32) {
        self.way = [x, z].map(|v| (v.clamp(-1.0, 1.0) * 127.0) as i8);
    }
}

/// Where someone without a player walks, in metres per second to the east. Only the server
/// knows it.
#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
#[require(Roams)]
pub struct Errand(f32);

/// The number of the player, from which clients choose a colour. Villagers have one too.
#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
#[require(Replicated, Transform)]
pub struct Person(pub u64);

impl Drive for Walker {
    type Input = Keys;
    type World = Query<'static, 'static, &'static Place>;

    fn check(input: Keys) -> Keys {
        input
    }

    fn held(input: &Keys) -> Keys {
        Keys {
            jump: false,
            ..*input
        }
    }

    fn step(&mut self, body: &mut Body, input: &Keys, places: &Query<&Place>, seconds: f32) {
        let place = places.iter().next().copied().unwrap_or_default();
        let mut at = body.position - Position::default();
        let is_on_ground = at.y <= 0.0;
        self.rise = match (is_on_ground, input.jump) {
            (true, true) => JUMP,
            (true, false) => 0.0,
            (false, _) => self.rise - GRAVITY * seconds,
        };
        let way = Vec3::new(input.way[0].into(), 0.0, input.way[1].into()) / 127.0;
        let way = way.clamp_length_max(1.0);
        if way != Vec3::ZERO {
            body.rotation = Quat::from_rotation_y((-way.x).atan2(-way.z));
        }
        at += (way * SPEED + Vec3::Y * self.rise) * seconds;
        at.y = at.y.max(0.0);
        let reach = PILLAR / 2.0 + WIDTH;
        for [x, z] in place.pillars() {
            let (from_x, from_z) = (at.x - x, at.z - z);
            if from_x.abs() < reach && from_z.abs() < reach {
                // Out on the nearest side, so that it slides along.
                if from_x.abs() > from_z.abs() {
                    at.x = x + reach.copysign(from_x);
                } else {
                    at.z = z + reach.copysign(from_z);
                }
            }
        }
        let edge = place.edge();
        (at.x, at.z) = (at.x.clamp(-edge, edge), at.z.clamp(-edge, edge));
        body.position = Position::default() + at;
    }
}

/// Builds an application with everything that server and clients share.
pub fn app() -> App {
    let mut app = App::new();
    app.preset(Preset::shooter())
        .add_gem(WorldGem)
        .add_gem(ReplicationGem);
    app.replicate::<Person>("stroll/person", 1)
        .replicate::<Place>("stroll/place", 1)
        .replicate::<Shown>("stroll/shown", 1)
        .replicate::<Gold>("stroll/gold", 1)
        .drive::<Walker>("stroll/walker", 1);
    app
}

/// What server and clients have to agree on.
pub fn protocol() -> Protocol {
    let mut app = app();
    app.build().expect("the gems fit together");
    app.protocol(VERSION)
}

/// A town and its rooms, for the clients of a server.
///
/// # Panics
///
/// If the gems do not fit together.
pub fn worlds(link: ServerLink, status: Option<StatusPage>) -> Worlds {
    let build = |kind, place, region: Option<(Map, Area)>| {
        let status = status.clone();
        move || {
            let area = region.as_ref().map(|(_, area)| *area);
            let mut app = app();
            app.add_gem(RulesGem { place, area });
            if let Some((map, area)) = &region {
                app.insert_resource(Region::new(map, *area));
            }
            if let Some(page) = status.clone() {
                app.add_gem(StatusGem { page, kind });
            }
            app
        }
    };
    let map = Map::new(SIGHT);
    let border = Position::default() + Vec3::X * BORDER;
    let (west, east) = Area::EVERYWHERE.cut_x(border);
    let mut worlds = Worlds::new(link);
    worlds
        .kind(
            "town",
            1_000,
            build("town", Place::Town, Some((map.clone(), west))),
        )
        .kind(
            "town, east",
            1_000,
            build("town, east", Place::Town, Some((map, east))),
        )
        .kind("room", 4, build("room", Place::Room, None));
    let town = worlds.open("town").expect("the gems fit together");
    worlds.open("town, east").expect("the gems fit together");
    worlds.entry(move |_, _| Some(town));
    worlds
}

/// The rules, which only the server knows.
#[derive(Clone, Copy, Debug)]
pub struct RulesGem {
    /// What this world is.
    pub place: Place,
    /// Which part of it, if it has several.
    pub area: Option<Area>,
}

impl Gem for RulesGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<ReplicationGem>();
    }

    fn build(&self, app: &mut App) {
        app.travels::<Purse>("stroll/purse", 1);
        app.crosses::<Errand>("stroll/errand", 1);
        let is_here = |x, z| {
            let at = Position::default() + Vec3::new(x, 0.0, z);
            self.area.is_none_or(|area| area.contains(at))
        };
        // Only one region has it, and everyone on the map sees it.
        if is_here(0.0, 0.0) {
            app.world_mut().spawn((Replicated, self.place));
        }
        for i in 0..VILLAGERS {
            // Between the pillars.
            let (x, z) = (i as f32 * 8.0 - 44.0, (i % 6) as f32 * 14.0 - 35.0);
            if self.place == Place::Town && is_here(x, z) {
                let speed = if i % 2 == 0 { 2.5 } else { -3.5 };
                let at = Transform::at(Vec3::new(x, 0.0, z));
                app.world_mut().spawn((Person(100 + i), Errand(speed), at));
            }
        }
        let before = (welcome, clear_up, run_errands)
            .chain()
            .after(ReplicationSet::Receive);
        app.add_systems(FixedUpdate, before.before(ReplicationSet::Drive));
        let after = (collect, go).chain().after(ReplicationSet::Drive);
        app.add_systems(FixedUpdate, after);
        if self.place == Place::Room {
            for i in 0..PIECES {
                let turn = i as f32 / PIECES as f32 * std::f32::consts::TAU;
                let at = Vec3::new(turn.sin(), 0.0, turn.cos()) * 6.0;
                app.world_mut().spawn((Gold, Transform::at(at)));
            }
            app.add_systems(FixedUpdate, close_when_empty);
        } else {
            app.add_systems(FixedUpdate, report);
        }
    }
}

type New<'a> = (Entity, &'a Player, Option<&'a Purse>, Has<Crossed>);

/// The same for newcomers and for those who come from another world.
fn welcome(mut commands: Commands, new: Query<New, Added<Player>>) {
    for (player, &Player { client, id }, purse, has_crossed) in &new {
        if has_crossed {
            // With their character, and they do not notice.
            log::info!(player = id.0, "came over the border");
            continue;
        }
        let purse = purse.copied().unwrap_or_default();
        commands.entity(player).insert((
            purse,
            Viewpoint {
                position: Position::default(),
                // Everyone sees everyone here.
                radius: SIGHT,
            },
        ));
        // Next to each other, and away from the gate.
        let turn = id.0 as f32 * 2.4;
        let at = Vec3::new(turn.cos() * 2.0, 0.0, 4.0 + turn.sin() * 2.0);
        commands.spawn((
            Person(id.0),
            Walker::default(),
            Shown(purse.0),
            DrivenBy(client),
            Transform::at(at),
        ));
    }
}

type People<'w, 's, T> = Query<'w, 's, (&'static DrivenBy, &'static Sector, &'static Transform, T)>;

fn collect(
    mut commands: Commands,
    mut people: People<&mut Shown>,
    gold: Query<(Entity, &Sector, &Transform), With<Gold>>,
    mut players: Query<(&Player, &mut Purse)>,
) {
    for (piece, sector, transform) in &gold {
        let at = Position::new(*sector, transform.translation);
        let near = people.iter_mut().find(|(_, sector, transform, _)| {
            (Position::new(**sector, transform.translation) - at).length() < REACH
        });
        let Some((by, _, _, mut shown)) = near else {
            continue;
        };
        let mut players = players.iter_mut();
        if let Some((_, mut purse)) = players.find(|(player, _)| player.client == by.0) {
            purse.0 += 1;
            shown.0 = purse.0;
            commands.entity(piece).despawn();
        }
    }
}

fn run_errands(time: Res<TickTime>, mut people: Query<(&Sector, &mut Transform, &mut Errand)>) {
    for (sector, mut transform, mut errand) in &mut people {
        let at = Position::new(*sector, transform.translation) - Position::default();
        if at.x.abs() > Place::Town.edge() - 5.0 {
            errand.0 = errand.0.abs() * -at.x.signum();
        }
        transform.translation.x += errand.0 * time.delta.as_secs_f32();
        transform.rotation = Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
    }
}

/// On the way to this world. Otherwise each tick on the gate would open another room.
#[derive(Component)]
struct Going;

fn go(
    mut commands: Commands,
    link: Res<ServerLink>,
    place: Query<&Place>,
    people: People<()>,
    players: Query<(Entity, &Player), Without<Going>>,
    mut refused: MessageReader<Refused>,
) {
    for refused in refused.read() {
        // Tries again, if they are still there.
        if let Ok(mut player) = commands.get_entity(refused.player) {
            player.try_remove::<Going>();
        }
    }
    let place = place.iter().next().copied().unwrap_or_default();
    let gate = Position::default() + place.gate();
    for (by, sector, transform, ()) in &people {
        let at = Position::new(*sector, transform.translation);
        if (at - gate).length() > GATE {
            continue;
        }
        let Some((player, _)) = players.iter().find(|(_, player)| player.client == by.0) else {
            continue;
        };
        let (kind, may_open) = match place {
            Place::Town => ("room", true),
            Place::Room => ("town", false),
        };
        let worlds = link.worlds();
        let mut open = worlds
            .iter()
            .filter(|world| world.kind == kind && !world.is_full());
        let world = open.next().map(|world| world.id);
        let world = world.or_else(|| may_open.then(|| link.open(kind)).flatten());
        if let Some(world) = world {
            link.travel(by.0, world);
            commands.entity(player).insert(Going);
        }
    }
}

/// Says how a region of the town is doing, while someone is there.
fn report(
    time: Res<TickTime>,
    stats: Res<TickStats>,
    link: Res<ServerLink>,
    players: Query<&Player>,
    mut times: Local<Vec<f32>>,
) {
    times.push(stats.last.as_secs_f32() * 1_000.0);
    let every = (10.0 / time.delta.as_secs_f32()) as usize;
    let players = players.iter().count();
    if times.len() < every || players == 0 {
        return;
    }
    times.sort_unstable_by(f32::total_cmp);
    let ms = |part: usize| format!("{:.2}", times[(times.len() - 1) * part / 100]);
    let (median_ms, p99_ms) = (ms(50), ms(99));
    let worlds = link.worlds().len();
    log::info!(
        players,
        median_ms,
        p99_ms,
        dropped = stats.dropped,
        worlds,
        "ticks"
    );
    times.clear();
}

/// Rooms that nobody has a place in for five seconds are closed. The places of those whose
/// connection is lost count too.
fn close_when_empty(
    time: Res<TickTime>,
    link: Res<ServerLink>,
    id: Option<Res<WorldId>>,
    mut last: Local<u64>,
    mut exit: ResMut<ExitRequest>,
) {
    let worlds = link.worlds();
    let me = worlds
        .iter()
        .find(|world| id.as_ref().is_some_and(|id| world.id == **id));
    if me.is_none_or(|me| me.players > 0) {
        *last = time.tick;
    } else if time.delta.as_secs_f32() * (time.tick - *last) as f32 > 5.0 {
        exit.exit(AppExit::Success);
    }
}

/// Characters go with their player. Not a tick later: if the other world has just closed, the
/// player is back by then, and would have two.
fn clear_up(
    mut commands: Commands,
    people: Query<(Entity, &DrivenBy)>,
    players: Query<&Player, Without<Leaving>>,
) {
    for (entity, by) in &people {
        if !players.iter().any(|player| player.client == by.0) {
            commands.entity(entity).despawn();
        }
    }
}

/// The value after a name such as `--player` on the command line, or another one.
///
/// # Errors
///
/// If it cannot be read.
pub fn argument<T: std::str::FromStr>(name: &str, otherwise: T) -> Result<T, String> {
    let Some(value) = std::env::args().skip_while(|a| a != name).nth(1) else {
        return Ok(otherwise);
    };
    let wrong = |_| format!("{name} cannot be `{value}`");
    value.parse().map_err(wrong)
}

#[cfg(test)]
mod tests {
    use ae_gem_net::{Conditions, PlayerId, Rehearsal};
    use ae_gem_replication::Pilot;

    use super::*;

    /// Walks to places until a condition holds. Says how many ticks it took.
    struct Game {
        network: Rehearsal,
        worlds: Worlds,
        client: App,
    }

    impl Game {
        fn new() -> Self {
            let (mut network, link) = Rehearsal::new(Conditions {
                delay: 4,
                jitter: 2,
                loss: 0.02,
            });
            let mut client = app();
            network.set_step(client.world().resource::<TickTime>().delta);
            client.insert_resource(network.connect(PlayerId(1)));
            Self {
                network,
                worlds: worlds(link, None),
                client,
            }
        }

        fn place(&mut self) -> Option<Place> {
            let world = self.client.world_mut();
            world.query::<&Place>().iter(world).next().copied()
        }

        fn gold(&mut self) -> u32 {
            let world = self.client.world_mut();
            let mut all = world.query::<&Shown>();
            all.iter(world).next().map_or(0, |shown| shown.0)
        }

        fn at(&self) -> Vec3 {
            let pilot = self.client.world().resource::<Pilot<Walker>>();
            pilot.body().position - Position::default()
        }

        fn nearest_gold(&mut self) -> Option<Vec3> {
            let at = self.at();
            let world = self.client.world_mut();
            let mut all = world.query_filtered::<(&Sector, &Transform), With<Gold>>();
            let places = all.iter(world).map(|(sector, transform)| {
                Position::new(*sector, transform.translation) - Position::default()
            });
            places.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))
        }

        fn step(&mut self, to: Vec3) {
            let way = (to - self.at()).normalize_or_zero();
            let mut pilot = self.client.world_mut().resource_mut::<Pilot<Walker>>();
            pilot.input.walk(way.x, way.z);
            self.network.step();
            let tick = self.client.world().resource::<TickTime>().delta;
            self.worlds.step(tick);
            self.client.run_ticks(1).unwrap();
        }

        fn walk(&mut self, to: impl Fn(&mut Self) -> Vec3, until: impl Fn(&mut Self) -> bool) {
            for _ in 0..3_000 {
                if until(self) {
                    return;
                }
                let to = to(self);
                self.step(to);
            }
            panic!("it does not get there: {} in {:?}", self.at(), self.place());
        }
    }

    #[test]
    fn gold_from_a_room_comes_back_to_the_town_and_the_room_closes() {
        let mut game = Game::new();
        let gate = |_: &mut Game| Place::Town.gate();
        game.walk(gate, |game| game.place() == Some(Place::Room));
        assert_eq!(
            game.worlds.list().len(),
            3,
            "one room, however long it takes"
        );
        let gold = |game: &mut Game| game.nearest_gold().unwrap_or_default();
        game.walk(gold, |game| game.gold() == PIECES as u32);
        // The town has the walls elsewhere, so this also shows that the client knows it.
        game.walk(gate, |game| game.place() == Some(Place::Town));
        game.walk(|_| Vec3::ZERO, |game| game.gold() == PIECES as u32);
        for _ in 0..6 * 60 {
            game.step(Vec3::ZERO);
        }
        assert_eq!(game.worlds.list().len(), 2);
        let pilot = game.client.world().resource::<Pilot<Walker>>();
        assert!(pilot.last_correction() < 0.001);
        assert!(game.at().length() < 0.2, "{}", game.at());
    }

    #[test]
    fn nobody_notices_the_border() {
        let mut game = Game::new();
        (0..60).for_each(|_| game.step(Vec3::ZERO));
        let people = |game: &mut Game| -> Vec<(u64, Entity)> {
            let world = game.client.world_mut();
            let mut all = world.query::<(&Person, Entity)>();
            let mut all: Vec<_> = all.iter(world).map(|(p, entity)| (p.0, entity)).collect();
            all.sort_unstable();
            all
        };
        let before = people(&mut game);
        assert_eq!(before.len() as u64, VILLAGERS + 1);
        let regions: Vec<_> = game.worlds.list().iter().map(|world| world.id).collect();
        let mut was_in = [false; 2];
        // Between two rows of pillars, to the east and back, twice.
        for to in [50.0, 0.0, 50.0, 0.0] {
            for _ in 0..700 {
                game.step(Vec3::new(to, 0.0, 7.0));
                assert_eq!(people(&mut game), before);
                assert_eq!(game.place(), Some(Place::Town));
                let pilot = game.client.world().resource::<Pilot<Walker>>();
                assert!(pilot.last_correction() < 0.05);
                for (was, id) in was_in.iter_mut().zip(&regions) {
                    let world = game.worlds.app(*id).unwrap().world_mut();
                    *was |= world.query::<&Player>().iter(world).count() == 1;
                }
            }
            let is_east = to > BORDER;
            assert!(std::mem::take(&mut was_in[usize::from(is_east)]));
        }
    }

    #[test]
    fn nobody_walks_through_a_pillar_or_out_of_the_world() {
        for place in [Place::Town, Place::Room] {
            let mut world = World::new();
            world.spawn(place);
            let mut state = world.query::<&Place>();
            let places = state.query(&world);
            let mut walker = Walker::default();
            let mut body = Body::default();
            let mut keys = Keys::default();
            for i in 0..20_000 {
                let turn = (i / 90) as f32 * 1.7;
                keys.walk(turn.cos(), turn.sin());
                keys.jump = i % 70 == 0;
                walker.step(&mut body, &keys, &places, 1.0 / 60.0);
                let at = body.position - Position::default();
                let edge = place.edge();
                assert!(at.x.abs() <= edge && at.z.abs() <= edge && (0.0..2.0).contains(&at.y));
                for [x, z] in place.pillars() {
                    let inside = PILLAR / 2.0 - 0.01;
                    let is_out = (at.x - x).abs() > inside || (at.z - z).abs() > inside;
                    assert!(is_out, "{at}");
                }
            }
        }
    }
}
