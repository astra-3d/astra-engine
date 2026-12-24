//! What is dangerous for a while, such as a grenade or a fire, and who has noticed it.

use astra_engine::prelude::*;

/// Makes everything around an entity dangerous. Those with [`Senses`](crate::Senses) notice it
/// when they see it, and their scripts can run away with [`dodge`](crate::Tactics::dodge). Nobody
/// chooses cover or a place to shoot from in it.
///
/// It hurts nobody by itself.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Danger {
    /// How far it reaches, in metres.
    pub reach: f32,
    /// How many seconds it goes on. Then this component goes away. It can be endless.
    pub left: f32,
}

impl Danger {
    /// One that stays until somebody takes it away.
    pub fn new(reach: f32) -> Self {
        Self {
            reach,
            left: f32::INFINITY,
        }
    }

    /// One that is over after some seconds.
    pub fn lasting(reach: f32, seconds: f32) -> Self {
        Self {
            reach,
            left: seconds,
        }
    }
}

/// A [`Danger`] at its place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Threat {
    /// What is dangerous.
    pub who: Entity,
    /// Where it is.
    pub place: Position,
    /// How far it reaches, in metres.
    pub reach: f32,
    /// How many seconds are left.
    pub left: f32,
}

/// All that is dangerous in this tick.
#[derive(Resource, Default)]
pub(crate) struct Dangers(pub Vec<Threat>);

impl Dangers {
    pub fn of(&self, who: Entity) -> Option<&Threat> {
        self.0.iter().find(|threat| threat.who == who)
    }

    /// Whether a place is in reach of something, except for one.
    pub fn reaches(&self, place: Position, except: Option<Entity>) -> bool {
        let is_in = |t: &Threat| (t.place - place).length() < t.reach && Some(t.who) != except;
        self.0.iter().any(is_in)
    }

    /// The nearest danger that somebody knows of. What it knew before stays known as long as it
    /// is near, even behind a wall, or it would come out again too early.
    pub fn noticed(
        &self,
        before: Option<Entity>,
        at: Position,
        sees: impl Fn(&Threat) -> bool,
    ) -> Option<Entity> {
        let far = |t: &Threat| (t.place - at).length();
        let near = self.0.iter().filter(|t| {
            let is_known = before == Some(t.who);
            far(t) < t.reach * if is_known { 1.5 } else { 1.1 } && (is_known || sees(t))
        });
        near.min_by(|a, b| (far(a) - a.reach).total_cmp(&(far(b) - b.reach)))
            .map(|t| t.who)
    }
}

pub(crate) fn gather(
    mut all: Query<(Entity, &mut Danger, &Sector, &Transform)>,
    mut dangers: ResMut<Dangers>,
    time: Res<TickTime>,
    mut commands: Commands,
) {
    if all.is_empty() && dangers.0.is_empty() {
        return;
    }
    dangers.0.clear();
    let delta = time.delta.as_secs_f32();
    for (who, mut danger, sector, transform) in &mut all {
        let danger = danger.bypass_change_detection();
        danger.left -= delta;
        if danger.left <= 0.0 {
            commands.entity(who).remove::<Danger>();
        } else if danger.reach > 0.0 && transform.translation.is_finite() {
            dangers.0.push(Threat {
                who,
                place: Position::new(*sector, transform.translation),
                reach: danger.reach,
                left: danger.left,
            });
        }
    }
}
