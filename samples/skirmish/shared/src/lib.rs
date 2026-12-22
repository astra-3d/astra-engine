//! The rules of a small game: every player has a few units and sends them around, between
//! others that wander.

use ae_gem_net::Protocol;
use ae_gem_replication::{
    FromPlayer, NetId, Player, Replicate, Replicated, ReplicationGem, ReplicationSet, Sight,
    Viewpoint,
};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Raised when old clients can no longer play.
const VERSION: u32 = 1;

/// Half the side of the square that the game takes place in, in metres.
pub const EDGE: f32 = 1_435.0;

/// How far a player sees, in metres.
pub const SIGHT: f32 = 512.0;

/// Units of a new player.
const UNITS: usize = 5;

/// Metres per second.
const SPEED: f32 = 6.0;

/// The name in the certificate of the server.
pub const SERVER_NAME: &str = "skirmish";

/// Something that walks.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[require(Replicated, Transform)]
pub struct Unit {
    /// The number of the player, or 0 for one that wanders by itself.
    pub owner: u64,
}

/// A place on the ground, as commands contain it.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Place {
    sector: [i32; 2],
    local: [f32; 2],
}

impl From<Position> for Place {
    fn from(at: Position) -> Self {
        Self {
            sector: [at.sector.x, at.sector.z],
            local: [at.local.x, at.local.z],
        }
    }
}

impl Place {
    /// Where that is, or none if it is not in the world. A client can send any numbers.
    fn check(self) -> Option<Position> {
        let [x, z] = self.local;
        let is_near = self.sector.iter().all(|sector| sector.abs() <= 2);
        if !is_near || !(x.abs() <= 1_024.0 && z.abs() <= 1_024.0) {
            return None;
        }
        let [sector_x, sector_z] = self.sector;
        let at = Position::new(Sector::new(sector_x, sector_z), Vec3::new(x, 0.0, z));
        let way = at - Position::default();
        (way.x.abs() <= EDGE && way.z.abs() <= EDGE).then_some(at)
    }
}

/// Sends units to a place.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct March {
    /// Those of the player. Others stay where they are.
    pub units: Vec<NetId>,
    /// Where to.
    pub to: Place,
}

/// Moves what the player sees.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Look {
    /// The middle of it.
    pub at: Place,
}

/// What server and clients share: the names of all that travels.
#[derive(Clone, Copy, Debug, Default)]
pub struct SkirmishGem;

impl Gem for SkirmishGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<ReplicationGem>();
    }

    fn build(&self, app: &mut App) {
        app.replicate::<Unit>("skirmish/unit", 1)
            .command::<March>("skirmish/march", 1, 10)
            .command::<Look>("skirmish/look", 1, 20);
    }
}

/// Builds an application with everything that server and clients share.
pub fn app() -> App {
    let mut app = App::new();
    app.add_gem(WorldGem)
        .add_gem(ReplicationGem)
        .add_gem(SkirmishGem);
    app
}

/// What server and clients have to agree on.
pub fn protocol() -> Protocol {
    let mut app = app();
    app.build().expect("the gems fit together");
    app.protocol(VERSION)
}

/// The rules, which only the server knows.
#[derive(Clone, Copy, Debug, Default)]
pub struct RulesGem {
    /// How many units wander around by themselves.
    pub wanderers: usize,
}

/// Where a unit walks to. Clients do not get to know it.
#[derive(Component, Clone, Copy, Debug)]
struct Goal(Position);

#[derive(Resource)]
struct Dice(u64);

impl Dice {
    /// A number from 0 to 1.
    fn roll(&mut self) -> f32 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (self.0 >> 40) as f32 / (1_u32 << 24) as f32
    }

    /// Somewhere in the world, but not close to the edge.
    fn place(&mut self, from_edge: f32) -> Position {
        let side = 2.0 * (EDGE - from_edge);
        let (x, z) = ((self.roll() - 0.5) * side, (self.roll() - 0.5) * side);
        Position::default() + Vec3::new(x, 0.0, z)
    }
}

impl Gem for RulesGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<SkirmishGem>();
    }

    fn build(&self, app: &mut App) {
        let count = self.wanderers;
        let spawn = move |mut commands: Commands, mut dice: ResMut<Dice>| {
            for _ in 0..count {
                let (at, goal) = (dice.place(0.0), dice.place(0.0));
                commands.spawn((unit(0, at), Goal(goal)));
            }
        };
        app.insert_resource(Dice(7))
            .add_systems(Startup, spawn)
            .add_systems(
                FixedUpdate,
                (welcome, clear_up, march, look, walk)
                    .chain()
                    .after(ReplicationSet::Receive),
            );
    }
}

fn unit(owner: u64, at: Position) -> impl Bundle {
    (Unit { owner }, at.sector, Transform::at(at.local))
}

fn welcome(
    mut commands: Commands,
    mut dice: ResMut<Dice>,
    new: Query<(Entity, &Player), Added<Player>>,
) {
    for (entity, player) in &new {
        let home = dice.place(SIGHT);
        commands.entity(entity).insert(Viewpoint {
            position: home,
            radius: SIGHT,
        });
        for i in 0..UNITS {
            let at = home + around(i, UNITS);
            commands.spawn(unit(player.id.0, at));
        }
    }
}

/// Places next to each other in a circle.
fn around(i: usize, count: usize) -> Vec3 {
    let turn = std::f32::consts::TAU * i as f32 / count as f32;
    let radius = 2.0 + count as f32 * 0.5;
    Vec3::new(turn.cos(), 0.0, turn.sin()) * radius
}

/// Units go with their player.
fn clear_up(
    mut commands: Commands,
    mut gone: RemovedComponents<Player>,
    players: Query<&Player>,
    units: Query<(Entity, &Unit)>,
) {
    if gone.read().count() == 0 {
        return;
    }
    for (entity, unit) in &units {
        if unit.owner != 0 && !players.iter().any(|player| player.id.0 == unit.owner) {
            commands.entity(entity).despawn();
        }
    }
}

fn march(
    mut commands: Commands,
    mut orders: MessageReader<FromPlayer<March>>,
    sight: Sight,
    units: Query<&Unit>,
) {
    for order in orders.read() {
        let March { units: names, to } = &order.command;
        let Some(to) = to.check().filter(|_| names.len() <= 100) else {
            continue;
        };
        for (i, name) in names.iter().enumerate() {
            let entity = sight.entity(order.client, *name);
            let owned = entity.filter(|e| units.get(*e).is_ok_and(|u| u.owner == order.id.0));
            if let Some(entity) = owned {
                let place = if names.len() > 1 {
                    around(i, names.len())
                } else {
                    Vec3::ZERO
                };
                commands.entity(entity).insert(Goal(to + place));
            }
        }
    }
}

fn look(mut orders: MessageReader<FromPlayer<Look>>, mut viewpoints: Query<&mut Viewpoint>) {
    for order in orders.read() {
        if let Some(at) = order.command.at.check()
            && let Ok(mut viewpoint) = viewpoints.get_mut(order.player)
        {
            viewpoint.position = at;
        }
    }
}

fn walk(
    mut commands: Commands,
    time: Res<TickTime>,
    mut dice: ResMut<Dice>,
    mut units: Query<(Entity, &Unit, &mut Goal, &mut Sector, &mut Transform)>,
) {
    let step = SPEED * time.delta.as_secs_f32();
    for (entity, unit, mut goal, mut sector, mut transform) in &mut units {
        let at = Position {
            sector: *sector,
            local: transform.translation,
        };
        let way = goal.0 - at;
        let left = way.length();
        if left > step {
            transform.translation += way * (step / left);
            transform.rotation = Quat::from_rotation_y((-way.x).atan2(-way.z));
        } else if unit.owner == 0 {
            goal.0 = dice.place(0.0);
        } else {
            sector.set_if_neq(goal.0.sector);
            transform.translation = goal.0.local;
            commands.entity(entity).remove::<Goal>();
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

/// Where the server puts its certificate for clients on the same machine.
pub const CERTIFICATE: &str = "skirmish-certificate.der";
