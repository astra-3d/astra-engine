//! A crowd that walks must not touch the heap. The counter covers the whole process, so this
//! file has a single test.

use std::alloc::System as SystemAllocator;
use std::path::Path;
use std::sync::Arc;

use ae_gem_animation::{AnimationGem, Animator, Gait, Motions};
use astra_engine::prelude::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<SystemAllocator> = &INSTRUMENTED_SYSTEM;

fn walk(mut all: Query<&mut Transform>, time: Res<TickTime>) {
    for mut transform in &mut all {
        transform.translation.x += 1.5 * time.delta.as_secs_f32();
    }
}

#[test]
fn a_walking_crowd_allocates_nothing() {
    let file = "../../../crates/ae-editor/examples/project/models/mannequin.glb";
    let motions = Motions::read(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
    let motions = Arc::new(motions);
    let gait = Gait {
        motions: ["Idle", "Walk", "Jog_Fwd"].map(|name| motions.find(name)),
    };
    let mut app = App::new();
    app.add_gem(AnimationGem).add_systems(FixedUpdate, walk);
    app.run_ticks(0).unwrap();
    for i in 0..200_u8 {
        let place = Transform::at(Vec3::new(0.0, 0.0, f32::from(i)));
        let animator = Animator::new(motions.clone(), 0.0);
        app.world_mut().spawn((animator, gait, place));
    }
    app.run_ticks(100).unwrap();
    let region = Region::new(ALLOCATOR);
    app.run_ticks(100).unwrap();
    let used = region.change();
    assert_eq!((used.allocations, used.reallocations), (0, 0));
    let mut all = app.world_mut().query::<&Animator>();
    assert!(
        all.iter(app.world())
            .all(|a| Some(a.motion()) == motions.find("Walk"))
    );
}
