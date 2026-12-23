//! Real frame checks for culling, recovery and the drawing budget.

use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const SIZE: [u32; 2] = [320, 192];
const ID: EffectId = EffectId(1);
const SECTOR: Sector = Sector::new(1_000_000, -1_000_000);

fn setup(gpu: &Gpu) -> (App, Entity) {
    let mut app = App::new();
    app.add_gem(SceneGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(VfxViewport(SIZE))
        .insert_resource(
            VfxAsset::from_bytes(ID, include_bytes!("../examples/assets/dust.avfx")).unwrap(),
        );
    Picture::set_up(&mut app, gpu);
    let eye = app
        .world_mut()
        .spawn((Camera::default(), SECTOR, Transform::at(Vec3::Z * 5.)))
        .id();
    app.run_ticks(0).unwrap();
    app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
    (app, eye)
}

fn start(x: f32) -> Start {
    Start {
        id: ID,
        tick: 0,
        at: Position::new(SECTOR, Vec3::X * x),
    }
}

#[test]
fn sleeping_frees_all_work_and_waking_restores_the_same_instant() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, eye) = setup(&gpu);
    let empty = Picture::take(&mut app, SIZE);
    assert!(app.world_mut().resource_mut::<Playback>().play(start(0.)));
    for _ in 0..40 {
        app.run_ticks(1).unwrap();
        Picture::take(&mut app, SIZE);
    }
    let expected = Picture::take(&mut app, SIZE);
    assert_ne!(expected, empty);
    app.world_mut()
        .get_mut::<Transform>(eye)
        .unwrap()
        .translation
        .z = -5.;
    assert_eq!(Picture::take(&mut app, SIZE), empty);
    let stats = app.world().resource::<VfxStats>();
    assert_eq!(
        (stats.culled, stats.running, stats.groups, stats.dispatches),
        (1, 0, 0, 0)
    );
    assert!(!app.world().resource::<Playback>().is_empty());
    app.world_mut()
        .get_mut::<Transform>(eye)
        .unwrap()
        .translation
        .z = 5.;
    for frame in 1..=8 {
        let image = Picture::take(&mut app, SIZE);
        let stats = app.world().resource::<VfxStats>();
        assert!(stats.dispatches <= 8);
        if stats.warming == 0 {
            assert_eq!(frame, 8);
            assert_eq!(app.world().resource::<TickTime>().tick, 40);
            assert_eq!(image, expected);
            return;
        }
        assert_eq!(image, empty);
        assert_eq!(stats.groups, 0);
    }
    panic!("a second of dust should fit in eight frames of replay");
}

#[test]
fn a_tight_budget_keeps_the_higher_priority_effect_on_the_left() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, _) = setup(&gpu);
    app.insert_resource(VfxBudget::new(16, 2.).unwrap());
    let mut playback = app.world_mut().resource_mut::<Playback>();
    playback.spawn(start(1.), 1).unwrap();
    playback.spawn(start(-1.), 10).unwrap();
    app.run_ticks(2).unwrap();
    let tight = Picture::take(&mut app, SIZE);
    let stats = app.world().resource::<VfxStats>();
    assert_eq!((stats.running, stats.visible), (2, 1));
    let lit = |picture: &Picture, right: bool| {
        picture.pixels.iter().enumerate().any(|(i, p)| {
            let x = i as u32 % SIZE[0];
            (x >= SIZE[0] / 2) == right && p[0] > 4
        })
    };
    assert!(lit(&tight, false));
    assert!(!lit(&tight, true));
    app.insert_resource(VfxBudget::default());
    for _ in 0..3 {
        app.run_ticks(1).unwrap();
        Picture::take(&mut app, SIZE);
    }
    let full = Picture::take(&mut app, SIZE);
    assert!(lit(&full, false) && lit(&full, true));
    assert_eq!(app.world().resource::<VfxStats>().reduced, 0);
}

#[test]
fn crossing_a_sector_and_resizing_match_the_same_view_near_the_centre() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut reference, centre) = setup(&gpu);
    let (mut crossing, eye) = setup(&gpu);
    let next = Sector::new(SECTOR.x + 1, SECTOR.z);
    let edge = next.way_from(SECTOR).x * 0.5;
    for (app, x) in [(&mut reference, 0.), (&mut crossing, edge)] {
        assert!(app.world_mut().resource_mut::<Playback>().play(start(x)));
        app.run_ticks(2).unwrap();
    }
    let mut previous = None;
    for (dx, size) in [
        (-0.25, SIZE),
        (0.25, SIZE),
        (0.25, [192, 320]),
        (-0.25, SIZE),
    ] {
        let view = |app: &mut App, camera, x| {
            let pos = Position::new(SECTOR, Vec3::new(x, 0., 5.));
            let world = app.world_mut();
            *world.get_mut::<Sector>(camera).unwrap() = pos.sector;
            *world.get_mut::<Transform>(camera).unwrap() = Transform::at(pos.local);
            world.resource_mut::<VfxViewport>().0 = size;
            world.resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
            Picture::take(app, size)
        };
        let expected = view(&mut reference, centre, dx);
        let frame = view(&mut crossing, eye, edge + dx);
        assert_eq!(
            *crossing.world().get::<Sector>(eye).unwrap(),
            if dx > 0. { next } else { SECTOR }
        );
        assert!(frame.pixels.iter().any(|p| p[0] > 4));
        assert_eq!(frame, expected);
        assert_ne!(previous.as_ref(), Some(&frame));
        previous = Some(frame);
    }
}

#[test]
fn a_whole_group_can_expire_together() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = App::new();
    let finite = include_str!("../examples/assets/dust.avfx").replace(
        r#""nodes": ["#,
        r#""nodes": [{"id":5,"kind":"envelope","name":"Burst","at":[0,300],"settings":{"hold":0.5}},"#,
    );
    app.add_gem(SceneGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(VfxAsset::from_bytes(ID, finite.as_bytes()).unwrap());
    Picture::set_up(&mut app, &gpu);
    app.world_mut()
        .spawn((Camera::default(), SECTOR, Transform::at(Vec3::Z * 5.)));
    app.run_ticks(2).unwrap();
    app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
    let empty = Picture::take(&mut app, SIZE);
    for _ in 0..100 {
        app.world_mut()
            .resource_mut::<Playback>()
            .spawn(start(0.), 1)
            .unwrap();
    }
    assert_ne!(Picture::take(&mut app, SIZE), empty);
    assert_eq!(app.world().resource::<VfxStats>().running, 100);
    app.world_mut().resource_mut::<TickTime>().tick = 1000;
    assert_eq!(Picture::take(&mut app, SIZE), empty);
    assert!(app.world().resource::<Playback>().is_empty());
    let stats = app.world().resource::<VfxStats>();
    assert_eq!((stats.running, stats.groups, stats.dispatches), (0, 0, 0));
}
