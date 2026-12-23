//! A sea with waves that the wind makes.
//!
//! [`Sea`] is how the sea is meant to be, and [`Waves`] are the waves that follow from it.
//! [`Waves::surface`] answers how high the water is at a place and a [`Moment`]. It needs no
//! GPU, so a server can let ships float.
//!
//! The sea is a sum of up to [`ACTIVE`] waves out of [`SLOTS`] possible ones. A slot always
//! has the same length, direction and speed. The wind only decides how high its wave is, so
//! that a storm grows out of a calm sea without a jump.
//!
//! Slots and moments are whole numbers, and numbers that wrap around take the place of a
//! distance that grows. A million kilometres away, the waves are as exact as in the middle
//! of the world. They repeat after 65.5 km and after 54.6 minutes, without a seam.
//!
//! Waves shorter than 8 m are not in here. They carry little of the height, but most of what
//! light shows, so they belong to the drawing.
//!
//! # Network
//!
//! Nothing here replicates or persists by itself. Whoever has the same [`Sea`] and the same
//! [`Moment`] has the same water. A server has to send both; ticks do not serve as a moment,
//! because each region counts its own.

mod sea;
mod waves;

pub use sea::{Sea, Spectrum};
pub use waves::{ACTIVE, Moment, SHORT, SLOTS, Surface, Wave, Waves};

use astra_engine::prelude::*;

/// Keeps [`Waves`] in step with [`Sea`].
pub struct WaterGem;

/// When [`Waves`] follow a change of [`Sea`], in `FixedUpdate`.
#[derive(SystemSet, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WavesFollow;

impl Gem for WaterGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        let sea = Sea::default();
        app.insert_resource(Waves::of(&sea))
            .insert_resource(sea)
            .add_systems(
                FixedUpdate,
                follow.run_if(resource_changed::<Sea>).in_set(WavesFollow),
            );
    }
}

fn follow(sea: Res<Sea>, mut waves: ResMut<Waves>) {
    *waves = Waves::of(&sea);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waves_follow_the_sea() {
        let mut app = App::new();
        app.add_gem(WaterGem);
        app.run_ticks(1).unwrap();
        let before = app.world().resource::<Waves>().clone();
        app.world_mut().resource_mut::<Sea>().wind = [0.0, 20.0];
        app.run_ticks(1).unwrap();
        let after = app.world().resource::<Waves>();
        assert_ne!(&before, after);
        assert_eq!(*after, Waves::of(app.world().resource::<Sea>()));
    }
}
