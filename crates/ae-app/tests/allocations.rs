//! A steady tick must not touch the heap. The counter covers the whole process, so this
//! file has a single test.

use std::alloc::System as SystemAllocator;

use ae_app::*;
use ae_ecs::prelude::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<SystemAllocator> = &INSTRUMENTED_SYSTEM;

#[derive(Component)]
struct Position(f32);

#[derive(Component)]
struct Marked;

fn step(mut query: Query<&mut Position>) {
    for mut position in &mut query {
        position.0 += 1.0;
    }
}

/// Commands that change which components an entity has, every tick.
fn toggle(mut commands: Commands, units: Query<(Entity, Has<Marked>), With<Position>>) {
    for (unit, marked) in units.iter().take(10) {
        if marked {
            commands.entity(unit).remove::<Marked>();
        } else {
            commands.entity(unit).insert(Marked);
        }
    }
}

fn respawn(mut commands: Commands, units: Query<Entity, With<Position>>) {
    if let Some(unit) = units.iter().next() {
        commands.entity(unit).despawn();
        commands.spawn(Position(0.0));
    }
}

struct WorkGem;
impl Gem for WorkGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }
    fn build(&self, app: &mut App) {
        app.world_mut()
            .spawn_batch((0..1_000).map(|n| Position(n as f32)));
        app.add_systems(
            FixedUpdate,
            (
                step,
                toggle,
                respawn.run_if(|time: Res<TickTime>| time.tick.is_multiple_of(2)),
            )
                .chain(),
        );
    }
}

#[test]
fn a_steady_tick_does_not_allocate() {
    for timed in [false, true] {
        let mut app = App::new();
        app.add_gem(WorkGem).time_gems(timed);
        // Buffers reach their final size. The last to do so is Bevy's list of freed entity
        // ids, whose first block of 512 is only allocated after some hundred ticks.
        app.run_ticks(1_000).unwrap();
        let region = Region::new(ALLOCATOR);
        app.run_ticks(1_000).unwrap();
        let change = region.change();
        assert_eq!(
            (change.allocations, change.reallocations),
            (0, 0),
            "timed {timed}: {change:?}"
        );
    }
}
