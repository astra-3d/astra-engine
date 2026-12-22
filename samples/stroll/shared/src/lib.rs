//! The rules of a sample in which players walk, run into pillars and jump.

use ae_gem_net::Protocol;
use ae_gem_replication::{
    Body, Drive, DrivenBy, Player, Preset, Presets, Replicate, Replicated, ReplicationGem,
    ReplicationSet, Viewpoint,
};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// Raised when old clients can no longer play.
const VERSION: u32 = 1;

/// Metres per second.
const SPEED: f32 = 6.0;
const JUMP: f32 = 5.0;
const GRAVITY: f32 = 12.0;
/// Half the width of a character.
const WIDTH: f32 = 0.4;

/// Half the side of the square in which everyone walks.
pub const EDGE: f32 = 60.0;
/// The side of a pillar.
pub const PILLAR: f32 = 3.0;
/// The name in the certificate of the server.
pub const SERVER_NAME: &str = "stroll";
/// Where the server puts its certificate for clients on the same machine.
pub const CERTIFICATE: &str = "stroll-certificate.der";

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

/// The number of the player, from which clients choose a colour.
#[derive(Component, Clone, Copy, Debug, Serialize, Deserialize)]
#[require(Replicated, Transform)]
pub struct Person(pub u64);

/// The middle of each pillar. They are the same everywhere, so that clients can walk around
/// them without asking the server.
pub fn pillars() -> impl Iterator<Item = [f32; 2]> {
    let rows = (-3..=3).flat_map(|x| (-3..=3).map(move |z| [x, z]));
    let rows = rows.filter(|place| *place != [0, 0]);
    rows.map(|place| place.map(|n| n as f32 * 14.0))
}

impl Drive for Walker {
    type Input = Keys;
    type World = ();

    fn check(input: Keys) -> Keys {
        input
    }

    fn held(input: &Keys) -> Keys {
        Keys {
            jump: false,
            ..*input
        }
    }

    fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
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
        for [x, z] in pillars() {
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
        (at.x, at.z) = (at.x.clamp(-EDGE, EDGE), at.z.clamp(-EDGE, EDGE));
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
        .drive::<Walker>("stroll/walker", 1);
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
pub struct RulesGem;

impl Gem for RulesGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<ReplicationGem>();
    }

    fn build(&self, app: &mut App) {
        let rules = (welcome, clear_up).chain();
        app.add_systems(FixedUpdate, rules.after(ReplicationSet::Receive));
    }
}

fn welcome(mut commands: Commands, new: Query<(Entity, &Player), Added<Player>>) {
    for (player, &Player { client, id }) in &new {
        commands.entity(player).insert(Viewpoint {
            position: Position::default(),
            // Everyone sees everyone here.
            radius: 4.0 * EDGE,
        });
        // Next to each other, and away from the pillars.
        let turn = id.0 as f32 * 2.4;
        let at = Vec3::new(turn.cos(), 0.0, turn.sin()) * 4.0;
        commands.spawn((
            Person(id.0),
            Walker::default(),
            DrivenBy(client),
            Transform::at(at),
        ));
    }
}

/// Characters go with their player.
fn clear_up(mut commands: Commands, people: Query<(Entity, &DrivenBy)>, players: Query<&Player>) {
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
    use super::*;

    #[test]
    fn nobody_walks_through_a_pillar_or_out_of_the_world() {
        let mut walker = Walker::default();
        let mut body = Body::default();
        let mut keys = Keys::default();
        for i in 0..20_000 {
            let turn = (i / 90) as f32 * 1.7;
            keys.walk(turn.cos(), turn.sin());
            keys.jump = i % 70 == 0;
            walker.step(&mut body, &keys, &(), 1.0 / 60.0);
            let at = body.position - Position::default();
            assert!(at.x.abs() <= EDGE && at.z.abs() <= EDGE && (0.0..2.0).contains(&at.y));
            for [x, z] in pillars() {
                let inside = PILLAR / 2.0 - 0.01;
                assert!(
                    (at.x - x).abs() > inside || (at.z - z).abs() > inside,
                    "{at}"
                );
            }
        }
    }
}
