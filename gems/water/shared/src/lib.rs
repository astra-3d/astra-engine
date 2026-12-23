//! Water: a sea with waves that the wind makes, lakes and rivers, and things that float.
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
//! # All water
//!
//! | | |
//! |---|---|
//! | [`Bed`] | How deep the sea is, from a file that servers and clients share |
//! | [`Lake`], [`River`] | Components; [`Bodies`] has all of them in a grid |
//! | [`Waters`], [`WaterNow`] | Which water is at a place, how high, how deep, and how it flows |
//! | [`WaterMesh`] | Lakes and rivers as triangles |
//! | [`FloatGem`], [`Hull`] | Things that float. Nothing runs without this gem |
//! | [`Waters::ride`] | How a ship lies on the water, for ships that others steer |
//!
//! All of them have the waves of the one list in [`Waves`].
//!
//! # Shallow water
//!
//! Over a shallow bottom, each wave keeps only a part of its height, and of its way to the
//! side: [`held`]. Long waves feel the bottom first. The depth for it is [`Shallow::calm`],
//! which rises at most [`STEEPEST`] metres per metre, so that no wave folds over. Lakes and
//! rivers have no room for long waves; that is [`Shallow::reach`].
//!
//! [`SHALLOW_WGSL`] has the same for shaders, and a test compares both word for word:
//!
//! ```wgsl
//! // The part of a wave's height that is left. `number` is 2 pi divided by its length, `calm` the
//! // depth of `Shallow`, and `reach` the longest wave divided by 2 pi. It is exactly 1 for waves
//! // that do not feel the bottom.
//! fn held(number: f32, calm: f32, reach: f32) -> f32 {
//!     let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
//!     let room = min(max(number * reach - 1.0, 0.0), 1.0);
//!     return feel * feel * (3.0 - 2.0 * feel) * room;
//! }
//!
//! // How much more of it is left for each metre that the water gets deeper.
//! fn held_more(number: f32, calm: f32, reach: f32) -> f32 {
//!     let feel = min(max(number * calm * 0.6666667, 0.0), 1.0);
//!     let room = min(max(number * reach - 1.0, 0.0), 1.0);
//!     return 4.0 * feel * (1.0 - feel) * number * room;
//! }
//! ```
//!
//! A vertex shader finds `calm` and `reach` where the water is *at rest*, and multiplies the
//! height, the way to the side and the slopes of each wave by `held`. In the end, the height of
//! all waves together is at least `-0.9 * calm`. For the exact normal, each wave also adds its
//! full height times `held_more` times the slope of `calm` to its slope. Without that, the
//! normal is a little off where waves run up a slope, and no height is wrong.
//!
//! # Where waters meet
//!
//! [`River::into_water`] makes a river come down to exactly the level of a lake or the sea
//! before the shore, without waves. These begin at 0 on their side of the shore too, so there
//! is no step. Beyond the shore the lake or the sea rules, and the river only adds its current,
//! less and less. [`Waters::river_mesh`] has the same for drawing: points of the river in
//! another water have the level and waves of that water, and [`MeshPoint::share`] goes from 1
//! to 0. Draw the river after the other water, a little closer to the camera in depth, and
//! blend its color by `share`.
//!
//! # Network
//!
//! Nothing here replicates or persists by itself. Whoever has the same [`Sea`], the same
//! [`Moment`], the same [`Bed`] and the same lakes and rivers has the same water. The bed is an
//! asset, and lakes and rivers belong to the map. A server has to send the sea and the moment.
//! Ticks do not serve as a moment, because each region counts its own. Floating things need
//! no more than what is replicated of any [`Transform`]; for ships of others, the place and the
//! heading are enough with [`Waters::ride`].

mod bed;
mod bodies;
mod floating;
mod lake;
mod mesh;
mod refused;
mod river;
mod sea;
mod shallow;
mod surf;
mod waters;
mod waves;

pub use bed::{
    BED_BEFORE, BED_HIGHEST, BED_LOWEST, BED_QUADS, BED_SIDE, BED_SPACING, BED_STEPS, Bed, BedFile,
    BedPoint, Coast, Page, Shore,
};
pub use bodies::{Bodies, Body};
pub use floating::{Drift, FloatGem, Forces, HULL_PARTS, Hull, HullPart, HullsMove, Ride};
pub use lake::{LAKE_POINTS, Lake, LakeShape};
pub use mesh::{Detail, MeshPoint, WaterMesh};
pub use refused::Refused;
pub use river::{RIVER_POINTS, River, RiverPoint};
pub use sea::{Sea, Spectrum};
pub use shallow::{SHALLOW_WGSL, STEEPEST, Shallow, held, held_more, longest_wave};
pub use surf::{Lifted, Surf};
pub use waters::{Calm, Kind, Water, WaterNow, Waters};
pub use waves::{ACTIVE, Moment, SHORT, SLOTS, Surface, Wave, Waves};

use astra_engine::prelude::*;

/// Keeps [`Waves`] in step with [`Sea`], and [`Bodies`] with entities that have a [`Lake`] or a
/// [`River`].
///
/// It adds the resources [`Bed`], which is deep everywhere, and [`Moment`], unless they are
/// there already. The project sets the moment from its shared clock.
pub struct WaterGem;

/// When [`Waves`] follow a change of [`Sea`], and [`Bodies`] those of lakes and rivers, in
/// `FixedUpdate`.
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
            .init_resource::<Bed>()
            .init_resource::<Bodies>()
            .init_resource::<Moment>()
            .add_systems(
                FixedUpdate,
                (
                    follow.run_if(resource_changed::<Sea>),
                    follow_lakes,
                    follow_rivers,
                )
                    .in_set(WavesFollow),
            );
    }
}

fn follow(sea: Res<Sea>, mut waves: ResMut<Waves>) {
    *waves = Waves::of(&sea);
}

fn follow_lakes(
    changed: Query<(Entity, &Lake), Changed<Lake>>,
    mut gone: RemovedComponents<Lake>,
    mut bodies: ResMut<Bodies>,
) {
    for entity in gone.read() {
        if matches!(bodies.get(entity), Some(Body::Lake(_))) {
            bodies.remove(entity);
        }
    }
    for (entity, lake) in &changed {
        bodies.insert(entity, lake.clone());
    }
}

fn follow_rivers(
    changed: Query<(Entity, &River), Changed<River>>,
    mut gone: RemovedComponents<River>,
    mut bodies: ResMut<Bodies>,
) {
    for entity in gone.read() {
        if matches!(bodies.get(entity), Some(Body::River(_))) {
            bodies.remove(entity);
        }
    }
    for (entity, river) in &changed {
        bodies.insert(entity, river.clone());
    }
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

    #[test]
    fn bodies_follow_their_entities() {
        let mut app = App::new();
        app.add_gem(WaterGem);
        let corners = [[0.0, 0.0], [90.0, 0.0], [0.0, 90.0]];
        let shape = LakeShape {
            outline: corners.map(Vec2::from).to_vec(),
            ..LakeShape::default()
        };
        let lake = Lake::new(Sector::ORIGIN, shape).unwrap();
        let entity = app.world_mut().spawn(lake).id();
        app.run_ticks(1).unwrap();
        assert!(app.world().resource::<Bodies>().get(entity).is_some());
        app.world_mut().despawn(entity);
        app.run_ticks(1).unwrap();
        assert_eq!(app.world().resource::<Bodies>().iter().count(), 0);
    }
}
