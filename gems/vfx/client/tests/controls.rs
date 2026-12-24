//! Fixed-time pictures exercise the host inputs on a real GPU.
use ae_gem_terrain::{Page, PageId, Scale};
use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

const ID: EffectId = EffectId(1);
const SIZE: [u32; 2] = [384, 216];
const DUST: &[u8] = include_bytes!("../examples/assets/dust.avfx");
const ARC: &[u8] = include_bytes!("../examples/assets/arc.avfx");
const SECTOR: Sector = Sector::new(1_000_000, -1_000_000);

fn setup(gpu: &Gpu, asset: VfxAsset, at: Position, ground: Option<VfxGround>) -> (App, Handle) {
    let mut app = App::new();
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(SceneGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(asset);
    if let Some(g) = ground {
        app.insert_resource(g);
    }
    Picture::set_up(&mut app, gpu);
    let eye = at + Vec3::Z * 6.;
    app.world_mut()
        .spawn((Camera::default(), eye.sector, Transform::at(eye.local)));
    let start = Start {
        id: ID,
        at,
        tick: 0,
    };
    let handle = app
        .world_mut()
        .resource_mut::<Playback>()
        .spawn(start, 1)
        .unwrap();
    app.run_ticks(6).unwrap();
    app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
    (app, handle)
}

fn set(app: &mut App, h: Handle, values: &[(&str, Value)], attachment: Option<Attachment>) {
    let parameters = Parameters::new(values).unwrap();
    assert!(app.world_mut().resource_mut::<Playback>().configure(
        h,
        Controls {
            parameters,
            attachment
        }
    ));
}

fn count(p: &Picture, right: bool) -> usize {
    p.pixels
        .iter()
        .enumerate()
        .filter(|(i, c)| (*i as u32 % SIZE[0] >= SIZE[0] / 2) == right && c[0] > 4)
        .count()
}

#[test]
fn editing_at_one_tick_changes_colour_size_strength_and_aim() {
    let Some(gpu) = Gpu::for_test() else { return };
    let at = Position::new(SECTOR, Vec3::ZERO);
    let (mut app, h) = setup(&gpu, VfxAsset::from_bytes(ID, DUST).unwrap(), at, None);
    let a = Picture::take(&mut app, SIZE);
    let red = Value::Rgb([1., 0., 0.]);
    set(
        &mut app,
        h,
        &[("colour", red), ("size", Value::Number(5.))],
        None,
    );
    let b = Picture::take(&mut app, SIZE);
    assert!(count(&b, false) + count(&b, true) > count(&a, false) + count(&a, true));
    assert!(b.pixels.iter().any(|p| p[0] > 32 && p[1] < 4 && p[2] < 4));
    set(&mut app, h, &[("strength", Value::Number(0.))], None);
    let dark = Picture::take(&mut app, SIZE);
    assert_eq!(count(&dark, true) + count(&dark, false), 0);
    set(&mut app, h, &[], None);
    assert_eq!(a, Picture::take(&mut app, SIZE));
    assert_eq!(app.world().resource::<VfxStats>().dispatches, 0);
    let (mut app, h) = setup(&gpu, VfxAsset::from_bytes(ID, ARC).unwrap(), at, None);
    let a = Picture::take(&mut app, SIZE);
    assert!(count(&a, true) > 10);
    set(
        &mut app,
        h,
        &[("target", Value::Point(at + Vec3::NEG_X * 2.))],
        None,
    );
    let b = Picture::take(&mut app, SIZE);
    assert!(count(&b, true) < count(&a, true));
    assert!(count(&b, false) > 10);
    set(&mut app, h, &[], None);
    assert_eq!(a, Picture::take(&mut app, SIZE));
}

#[test]
fn local_particles_follow_across_the_border_and_world_particles_stay() {
    let Some(gpu) = Gpu::for_test() else { return };
    let edge = Sector::new(SECTOR.x + 1, SECTOR.z).way_from(SECTOR) * 0.5;
    let at = Position::new(SECTOR, edge);
    for space in [Space::Local, Space::World] {
        let (mut app, h) = setup(&gpu, VfxAsset::from_bytes(ID, DUST).unwrap(), at, None);
        let left = at + Vec3::NEG_X;
        let entity = app
            .world_mut()
            .spawn((left.sector, Transform::at(left.local)))
            .id();
        set(
            &mut app,
            h,
            &[],
            Some(Attachment {
                entity,
                offset: Vec3::ZERO,
                space,
            }),
        );
        let a = Picture::take(&mut app, SIZE);
        assert!(count(&a, false) > 10 && count(&a, true) == 0);
        let right = at + Vec3::X;
        assert_ne!(right.sector, left.sector);
        app.world_mut()
            .entity_mut(entity)
            .insert((right.sector, Transform::at(right.local)));
        let b = Picture::take(&mut app, SIZE);
        match space {
            Space::Local => assert!(count(&b, true) > 10 && count(&b, false) == 0),
            Space::World => assert_eq!(a, b),
        }
        app.run_ticks(2).unwrap();
        let c = Picture::take(&mut app, SIZE);
        assert!(count(&c, true) > 0);
        assert_eq!(count(&c, false) > 0, space == Space::World);
        app.world_mut().despawn(entity);
        let empty = Picture::take(&mut app, SIZE);
        assert_eq!(count(&empty, true) + count(&empty, false), 0);
        assert!(app.world().resource::<Playback>().is_empty());
    }
}

#[test]
fn terrain_is_a_checked_snapshot_in_sector_coordinates() {
    let Some(gpu) = Gpu::for_test() else { return };
    let at = Position::new(SECTOR, Vec3::new(128., 0., 128.));
    let id = PageId::at(at, 0);
    let scale = Scale::for_range(0., 100.);
    let page = Page::flat(scale.number(1.));
    let other = Page::flat(0);
    assert!(VfxGround::new(id, scale, &[&page, &page, &other, &page], 1).is_none());
    assert!(VfxGround::new(id, scale, &[&page; 17], 1).is_none());
    let ground = VfxGround::new(id, scale, &[&page], 1).unwrap();
    let asset = || VfxAsset::from_bytes(ID, DUST).unwrap().on_ground().unwrap();
    let (mut app, _) = setup(&gpu, asset(), at, Some(ground));
    let raised = Picture::take(&mut app, SIZE);
    let ys: Vec<_> = raised
        .pixels
        .iter()
        .enumerate()
        .filter(|(_, p)| p[0] > 4)
        .map(|(i, _)| i as u32 / SIZE[0])
        .collect();
    assert!(ys.len() > 10 && ys.iter().all(|y| *y < SIZE[1] / 2 - 15));
    let (mut missing, _) = setup(&gpu, asset(), at, None);
    let empty = Picture::take(&mut missing, SIZE);
    assert_eq!(count(&empty, true) + count(&empty, false), 0);
    assert!(missing.world().resource::<Playback>().is_empty());
}

#[test]
fn skipped_draws_keep_the_birth_positions_of_a_moving_source() {
    let Some(gpu) = Gpu::for_test() else { return };
    let run = |draw: bool| {
        let at = Position::new(
            SECTOR,
            Sector::new(SECTOR.x + 1, SECTOR.z).way_from(SECTOR) * 0.5,
        );
        let (mut app, h) = setup(&gpu, VfxAsset::from_bytes(ID, DUST).unwrap(), at, None);
        let parent = app
            .world_mut()
            .spawn((at.sector, Transform::at(at.local)))
            .id();
        set(
            &mut app,
            h,
            &[],
            Some(Attachment {
                entity: parent,
                space: Space::World,
                offset: Vec3::ZERO,
            }),
        );
        for tick in 0..140 {
            let x = (tick % 40) as f32 * 0.1 - 2.;
            let source = at + Vec3::X * x;
            app.world_mut()
                .entity_mut(parent)
                .insert((source.sector, Transform::at(source.local)));
            app.run_ticks(1).unwrap();
            if draw {
                Picture::take(&mut app, SIZE);
            }
        }
        for _ in 0..8 {
            let image = Picture::take(&mut app, SIZE);
            if app.world().resource::<VfxStats>().warming == 0 {
                assert!(count(&image, false) > 10 && count(&image, true) > 10);
                return image;
            }
        }
        panic!("the last live interval should fit within eight frames");
    };
    let continuous = run(true);
    let restored = run(false);
    assert_eq!(continuous, restored);
}

#[test]
fn editing_one_slot_at_a_frozen_tick_leaves_the_other_alone() {
    let Some(gpu) = Gpu::for_test() else { return };
    let at = Position::new(SECTOR, Vec3::ZERO);
    let (mut app, _) = setup(&gpu, VfxAsset::from_bytes(ID, DUST).unwrap(), at, None);
    let first = Picture::take(&mut app, SIZE);
    let second = app
        .world_mut()
        .resource_mut::<Playback>()
        .spawn(
            Start {
                id: ID,
                at: at + Vec3::X * 2.,
                tick: 0,
            },
            1,
        )
        .unwrap();
    let both = Picture::take(&mut app, SIZE);
    assert!(count(&both, true) > count(&first, true));
    set(&mut app, second, &[("strength", Value::Number(0.))], None);
    assert_eq!(Picture::take(&mut app, SIZE), first);
    set(&mut app, second, &[], None);
    assert_eq!(Picture::take(&mut app, SIZE), both);
    assert_eq!(app.world().resource::<VfxStats>().dispatches, 0);
    app.world_mut().resource_mut::<Playback>().cancel(second);
    assert_eq!(Picture::take(&mut app, SIZE), first);
}

#[derive(Resource, Default)]
struct Ends(Vec<Handle>);

script! {
    /// Waits for its effect.
    struct Waits {}
}
impl Script for Waits {
    fn start(&mut self, me: &mut Me<'_>) {
        me.listen(|_: &mut Self, me: &mut Me<'_>, ended: &EffectEnded| {
            assert_eq!(ended.id, ID);
            me.world().resource_mut::<Ends>().0.push(ended.handle);
        });
    }
}

#[test]
fn a_script_hears_once_that_the_effect_of_its_object_has_ended() {
    let Some(gpu) = Gpu::for_test() else { return };
    let at = Position::new(SECTOR, Vec3::ZERO);
    // An envelope says when an effect is over. Without one, dust goes on for ever.
    let node = r#"{"id":5,"kind":"envelope","name":"Puff","at":[0,310],"settings":{}},"#;
    let short = std::str::from_utf8(DUST).unwrap();
    let short = short.replace("\"nodes\": [", &format!("\"nodes\": [{node}"));
    let (mut app, h) = setup(
        &gpu,
        VfxAsset::from_bytes(ID, short.as_bytes()).unwrap(),
        at,
        None,
    );
    app.add_script::<Waits>().init_resource::<Ends>();
    let entity = app.world_mut().spawn((at.sector, Transform::at(at.local)));
    let entity = entity.id();
    let part = astra_engine_client::scene::Part::new("Waits");
    astra_engine_client::scene::add_part(app.world_mut(), entity, part);
    let socket = Attachment {
        entity,
        offset: Vec3::ZERO,
        space: Space::Local,
    };
    set(&mut app, h, &[], Some(socket));
    app.run_ticks(1).unwrap();
    Picture::take(&mut app, SIZE);
    app.run_ticks(1).unwrap();
    assert!(
        app.world().resource::<Ends>().0.is_empty(),
        "it still plays"
    );
    app.run_ticks(1200).unwrap();
    for _ in 0..2 {
        Picture::take(&mut app, SIZE);
        app.run_ticks(2).unwrap();
    }
    assert_eq!(app.world().resource::<Ends>().0, [h]);
}
