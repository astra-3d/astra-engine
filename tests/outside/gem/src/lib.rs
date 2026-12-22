//! A gem maintained outside the engine's repository.
//!
//! It depends only on `astra-engine`. That its derives compile is part of the test.

use astra_engine::prelude::*;

/// Counts ticks and prints the count in the third.
#[derive(Default)]
pub struct OutsideGem;

#[derive(Resource, Default)]
struct Count(u32);

#[derive(Component)]
struct Counter;

#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Counting;

impl Gem for OutsideGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.init_resource::<Count>()
            .add_systems(Startup, |mut commands: Commands| {
                commands.spawn(Counter);
            })
            .add_systems(FixedUpdate, count.in_set(Counting));
    }
}

fn count(mut count: ResMut<Count>, counters: Query<&Counter>) {
    count.0 += counters.iter().count() as u32;
    if count.0 == 3 {
        println!("outside gem counted to 3");
    }
}
