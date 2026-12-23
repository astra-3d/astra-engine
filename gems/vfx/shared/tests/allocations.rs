//! Isolate the process-wide counter from the GPU driver and other tests.
use ae_gem_vfx::*;
use astra_engine::prelude::*;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use std::alloc::System as SystemAllocator;

#[global_allocator]
static ALLOCATOR: &StatsAlloc<SystemAllocator> = &INSTRUMENTED_SYSTEM;

#[test]
fn changing_a_thousand_live_sockets_does_not_grow_the_heap() {
    let mut playback = Playback::default();
    let start = Start {
        id: EffectId(1),
        at: Position::default(),
        tick: 0,
    };
    let mut handles: Vec<_> = (0..1000)
        .map(|_| playback.spawn(start, 1).unwrap())
        .collect();
    let mut update = |tick: usize| {
        for (i, h) in handles.iter_mut().enumerate() {
            if i == tick % 1000 {
                assert!(playback.cancel(*h));
                *h = playback
                    .spawn(
                        Start {
                            tick: tick as u64,
                            ..start
                        },
                        1,
                    )
                    .unwrap();
            }
            let parameters = Parameters::new(&[
                ("colour", Value::Rgb([0.4, 1., 1.])),
                ("strength", Value::Number((tick % 8) as f32)),
                ("size", Value::Number(1.5)),
            ])
            .unwrap();
            let attachment = Some(Attachment {
                entity: Entity::PLACEHOLDER,
                space: Space::World,
                offset: Vec3::X * i as f32,
            });
            assert!(playback.configure(
                *h,
                Controls {
                    parameters,
                    attachment
                }
            ));
        }
        assert!(playback.has_attachments());
        assert_eq!(playback.requests().count(), 1000);
    };
    for tick in 0..1000 {
        update(tick);
    }
    let region = Region::new(ALLOCATOR);
    for tick in 1000..2000 {
        update(tick);
    }
    let s = region.change();
    assert_eq!((s.allocations, s.reallocations), (0, 0));
}
