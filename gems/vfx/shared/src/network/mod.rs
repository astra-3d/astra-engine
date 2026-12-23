//! Server-owned cosmetic starts. Both peers install the same list before
//! asking for the protocol. No command lets a peer create a start.

use super::*;
use ae_gem_net::{ClientLink, ServerLink};
use ae_gem_replication::{Replicate, Replicated, ReplicationGem, ReplicationSet};
use serde::{Deserialize, Serialize};

mod receive;
mod send;
use receive::Mirror;
use send::Sources;
pub use send::start;

/// The primary playback slot is always local.
pub const MAX_ACTIVE: usize = CAPACITY - 1;

/// Both sides choose priority and expiry from game data.
#[derive(Clone, Copy, Debug)]
pub struct Rule {
    /// A checked asset known to the game.
    pub id: EffectId,
    /// Maximum lifetime in server ticks, from 1 to 3600.
    pub ticks: u32,
    /// Local admission and drawing priority.
    pub priority: u8,
    /// Enable a target only for lightning.
    pub lightning: bool,
}

#[derive(Resource)]
struct Rules(Vec<Rule>);

impl Rules {
    fn get(&self, id: EffectId) -> Option<Rule> {
        self.0
            .binary_search_by_key(&id.0, |r| r.id.0)
            .ok()
            .map(|i| self.0[i])
    }
}

/// Install on both sides with WorldGem, ReplicationGem and VfxGem.
/// Reject duplicate IDs and invalid lifetimes before registering anything.
/// Bump the game's protocol version when changing the rules or assets.
pub fn install(app: &mut App, rules: &[Rule]) -> bool {
    if rules.is_empty()
        || rules.len() > CAPACITY
        || rules.iter().any(|r| !(1..=3600).contains(&r.ticks))
        || app.world().contains_resource::<Rules>()
    {
        return false;
    }
    let mut sorted = rules.to_vec();
    sorted.sort_unstable_by_key(|r| r.id.0);
    if sorted.windows(2).any(|w| w[0].id == w[1].id) {
        return false;
    }
    app.insert_resource(Rules(sorted))
        .replicate::<Cue>("vfx/start", 1)
        .add_gem(Network);
    true
}

struct Network;
impl Gem for Network {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn requires(&self, needs: &mut Requirements) {
        needs.gem::<ReplicationGem>();
        needs.gem::<VfxGem>();
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<Sources>()
            .init_resource::<Mirror>()
            .add_systems(FixedUpdate, receive::sync.after(ReplicationSet::Receive))
            .add_systems(
                FixedLast,
                send::expire
                    .before(ReplicationSet::Send)
                    .run_if(resource_exists::<ServerLink>),
            );
    }
}

// Place travels in the standard Sector and Transform record. Fixed fields
// keep decoding independent of any length supplied by a peer.
#[derive(Component, Serialize, Deserialize)]
struct Cue {
    id: u32,
    tick: u32,
    seed: u32,
    colour: [f32; 3],
    strength: f32,
    size: f32,
    target: Option<([i32; 2], [f32; 3])>,
}

fn allowed(at: Position, params: Parameters, rule: Rule) -> bool {
    valid_position(at)
        && (-131072.0..131072.0).contains(&at.local.y)
        && params
            .target()
            .is_none_or(|p| rule.lightning && (p - at).length_squared() <= 4096. * 4096.)
}

impl Cue {
    fn check(&self, at: Position, rule: Rule) -> Option<Parameters> {
        let mut fields = [
            ("colour", Value::Rgb(self.colour)),
            ("strength", Value::Number(self.strength)),
            ("size", Value::Number(self.size)),
            ("target", Value::Point(Position::default())),
        ];
        let n = if let Some(([x, z], local)) = self.target {
            fields[3].1 = Value::Point(Position {
                sector: Sector::new(x, z),
                local: Vec3::from_array(local),
            });
            4
        } else {
            3
        };
        let params = Parameters::new(&fields[..n])?;
        allowed(at, params, rule).then_some(params)
    }
}

#[derive(Debug)]
pub(super) struct Remote {
    pub(super) seeds: Vec<Option<u32>>,
    pub(super) tick: u64,
}

impl Default for Remote {
    fn default() -> Self {
        Self {
            seeds: vec![None; CAPACITY],
            tick: 0,
        }
    }
}

fn hz(time: &TickTime) -> u64 {
    1_000_000_000 / time.delta.as_nanos() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fixed_fields_are_checked_again_on_receipt() {
        let rule = Rule {
            id: EffectId(1),
            ticks: 10,
            priority: 1,
            lightning: true,
        };
        let at = Position::default();
        let mut cue = Cue {
            id: 1,
            tick: 2,
            seed: 0,
            colour: [1.; 3],
            strength: 1.,
            size: 1.,
            target: None,
        };
        assert_eq!(cue.check(at, rule), Some(Parameters::default()));
        cue.target = Some(([0, 0], [0.; 3]));
        assert!(
            cue.check(
                at,
                Rule {
                    lightning: false,
                    ..rule
                }
            )
            .is_none()
        );
        cue.target = Some(([i32::MAX, 0], [0.; 3]));
        assert!(cue.check(at, rule).is_none());
        cue.target = Some(([0, 0], [f32::INFINITY; 3]));
        assert!(cue.check(at, rule).is_none());
        cue.target = None;
        cue.size = 0.;
        assert!(cue.check(at, rule).is_none());
        cue.size = 1.;
        cue.strength = 9.;
        assert!(cue.check(at, rule).is_none());
        cue.strength = 1.;
        cue.colour[0] = f32::NAN;
        assert!(cue.check(at, rule).is_none());
    }
}
