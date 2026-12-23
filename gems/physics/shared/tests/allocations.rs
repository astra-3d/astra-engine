//! Bodies that lie still must not touch the heap. The counter covers the whole process, so this
//! file has a single test.

use std::alloc::System as SystemAllocator;

use ae_gem_physics::{Body, Collider, Physics, PhysicsGem, Shape};
use astra_engine::prelude::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOCATOR: &StatsAlloc<SystemAllocator> = &INSTRUMENTED_SYSTEM;

#[test]
fn bodies_at_rest_allocate_nothing() {
    let mut app = App::new();
    app.add_gem(PhysicsGem);
    let floor = Collider::new(Shape::Box(Vec3::new(100.0, 1.0, 100.0)));
    let world = app.world_mut();
    world.spawn((floor, Transform::at(Vec3::Y * -0.5)));
    for i in 0..100_u8 {
        let place = Vec3::new(f32::from(i % 10) * 2.0, 0.5, f32::from(i / 10) * 2.0);
        let form = Collider::new(Shape::Box(Vec3::ONE));
        world.spawn((Body::default(), form, Transform::at(place)));
    }
    app.run_ticks(200).unwrap();
    assert_eq!(app.world().resource::<Physics>().awake(), 0);
    let region = Region::new(ALLOCATOR);
    app.run_ticks(100).unwrap();
    let used = region.change();
    assert_eq!((used.allocations, used.reallocations), (0, 0));
}
