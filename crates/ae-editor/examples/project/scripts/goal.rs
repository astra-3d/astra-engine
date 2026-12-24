use super::explorer::Explorer;
use astra_engine_client::prelude::*;

/// Said to everybody when the player has reached the goal.
pub struct Won;

script! {
    /// Ends the game when the player gets here. Its collider has to be a trigger.
    pub struct Goal {}
}

impl Script for Goal {
    fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
        if me.other(other).script::<Explorer>().is_some() {
            me.send_all(Won);
        }
    }
}
