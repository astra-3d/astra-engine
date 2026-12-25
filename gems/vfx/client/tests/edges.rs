//! Compare the worst patch of each frame with a reference at the same time.

use ae_gem_vfx_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    Edges, Kind, Look, Material, Picture, PointLight, SceneGem, ShadeArea, SunShade, Tone,
    WaitsForKinds,
};

const SIZE: [u32; 2] = [320, 192];
const ID: EffectId = EffectId(1);
const DUST: &[u8] = include_bytes!("../examples/assets/dust.avfx");
const EMBERS: &[u8] = include_bytes!("../examples/assets/embers.avfx");
const ARC: &[u8] = include_bytes!("../examples/assets/arc.avfx");

fn setup(gpu: &Gpu, asset: VfxAsset) -> (App, Entity) {
    let mut app = App::new();
    app.add_gem(SceneGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(asset);
    Picture::set_up(&mut app, gpu);
    let camera = app
        .world_mut()
        .spawn((
            Camera::default(),
            Sector::ORIGIN,
            Transform::at(Vec3::new(0., 0.55, 5.)),
        ))
        .id();
    let mut look = app.world_mut().resource_mut::<Look>();
    look.tone = Tone::Plain;
    look.edges = Edges::Off;
    look.exposure = 0.1;
    app.run_ticks(0).unwrap();
    assert!(app.world_mut().resource_mut::<Playback>().play(Start {
        id: ID,
        at: Position::new(Sector::ORIGIN, Vec3::ZERO),
        tick: 0,
    }));
    (app, camera)
}

fn linear(pixel: [u8; 4]) -> Vec3 {
    let [r, g, b, _] = pixel.map(|v| {
        let value = f32::from(v) / 255.;
        if value < 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    Vec3::new(r, g, b)
}

fn errors(image: &Picture, large: &Picture) -> Vec<Vec3> {
    let mut result = Vec::with_capacity(image.pixels.len());
    for y in 0..SIZE[1] {
        for x in 0..SIZE[0] {
            let exact: Vec3 = (0..16)
                .map(|i| linear(large.at(x * 4 + i % 4, y * 4 + i / 4)))
                .sum();
            result.push(linear(image.at(x, y)) - exact / 16.);
        }
    }
    result
}

fn check_tiles(now: &[Vec3], last: Option<&[Vec3]>) {
    let [width, height] = SIZE.map(|v| v as usize);
    assert_eq!(now.len(), width * height);
    let mut worst = Vec2::ZERO;
    for y in (0..height).step_by(16) {
        for x in (0..width).step_by(16) {
            let mut error = Vec2::ZERO;
            for row in y..y + 16 {
                for i in row * width + x..row * width + x + 16 {
                    error.x += now[i].abs().max_element();
                    if let Some(last) = last {
                        // Remove the change that was also in the reference.
                        error.y += (now[i] - last[i]).abs().max_element();
                    }
                }
            }
            worst = worst.max(error / 256.);
        }
    }
    eprintln!("worst errors {worst:?}");
    assert!(worst.x < 0.02, "worst spatial tile {}", worst.x);
    assert!(worst.y < 0.02, "worst change in a tile {}", worst.y);
}

#[test]
#[should_panic(expected = "worst change in a tile")]
fn one_bad_patch_cannot_hide_in_the_frame_average() {
    let mut before = vec![Vec3::ZERO; (SIZE[0] * SIZE[1]) as usize];
    let now = before.clone();
    before[..8].fill(Vec3::X);
    check_tiles(&now, Some(&before));
}

#[test]
fn stationary_and_moving_views_follow_the_reference() {
    let Some(gpu) = Gpu::for_test() else { return };
    for (name, source) in [("dust", DUST), ("embers", EMBERS), ("arc", ARC)] {
        // Each app runs Render exactly once per pair. No second advance of the
        // same app by the previous frame duration.
        let make = || setup(&gpu, VfxAsset::from_bytes(ID, source).unwrap());
        let (mut low, eye) = make();
        let (mut high, reference_eye) = make();
        let mut previous = None;
        for frame in 0..12 {
            let x = (frame - 5_i32).max(0) as f32 * 0.008;
            for (app, camera) in [(&mut low, eye), (&mut high, reference_eye)] {
                app.run_ticks(1).unwrap();
                app.world_mut()
                    .get_mut::<Transform>(camera)
                    .unwrap()
                    .translation
                    .x = x;
                app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
            }
            let image = Picture::take(&mut low, SIZE);
            let large = Picture::take(&mut high, SIZE.map(|n| n * 4));
            let instant = |app: &App| {
                let time = app.world().resource::<FrameTime>();
                (
                    app.world().resource::<TickTime>().tick,
                    time.fraction,
                    time.delta,
                )
            };
            assert_eq!(instant(&low), instant(&high));
            assert!(image.pixels.iter().any(|p| p[..3] != [0; 3]));
            assert!(large.pixels.iter().any(|p| p[..3] != [0; 3]));
            eprint!("{name} frame {frame} ");
            let current = errors(&image, &large);
            check_tiles(&current, previous.as_deref());
            previous = Some(current);
        }
    }
}

#[test]
fn a_wall_blocks_light_and_contact_fades_before_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, _) = setup(&gpu, VfxAsset::from_bytes(ID, DUST).unwrap().lit());
    app.run_ticks(2).unwrap();
    app.insert_resource(Sun {
        ambient: [0.; 3],
        color: [0.; 3],
        ..Sun::default()
    });
    let energy = |app: &mut App| {
        Picture::take(app, SIZE)
            .pixels
            .iter()
            .map(|p| linear(*p).x)
            .sum::<f32>()
    };
    assert_eq!(energy(&mut app), 0.);
    let origin = Position::new(Sector::ORIGIN, Vec3::ZERO);
    app.world_mut().resource_mut::<Sun>().color = [1.; 3];
    assert!(energy(&mut app) > 0.);
    // The unused map starts at zero transmission. Place it above the dust.
    app.world_mut().resource_mut::<SunShade>().area = Some(ShadeArea {
        center: origin + Vec3::Y * 5.,
        thick: 1.,
        spread: 100.,
    });
    assert_eq!(energy(&mut app), 0.);
    let lamp = app
        .world_mut()
        .spawn((
            PointLight::default(),
            Sector::ORIGIN,
            Transform::at(Vec3::Y),
        ))
        .id();
    assert!(energy(&mut app) > 0.);
    app.world_mut().despawn(lamp);
    assert_eq!(energy(&mut app), 0.);
    assert!(
        app.world_mut()
            .resource_mut::<VfxLights>()
            .add(origin, 2., [4.; 3])
    );
    let open = energy(&mut app);
    assert!(open > 0.);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let black = scene.add_material(Material {
        base_color: [0., 0., 0., 1.],
        ..Material::default()
    });
    let mesh = scene
        .add_mesh(&Mesh::cuboid(Vec3::new(4., 4., 0.1), black))
        .unwrap();
    let wall = app
        .world_mut()
        .spawn((MeshInstance(mesh), Sector::ORIGIN, Transform::at(Vec3::Z)))
        .id();
    assert_eq!(energy(&mut app), 0.);
    let mut partial = false;
    let mut last = 0.;
    for i in 0..=16 {
        app.world_mut()
            .get_mut::<Transform>(wall)
            .unwrap()
            .translation
            .z = 0.4 - i as f32 * 0.05;
        let current = energy(&mut app);
        assert!(current >= last);
        partial |= current > 0. && current < open;
        last = current;
    }
    assert!(partial);
    assert_eq!(last, open);
    Picture::take(&mut app, [640, 360]);
    assert_eq!(energy(&mut app), open);
}

#[path = "../examples/arena/mod.rs"]
mod arena;

fn range_view(gpu: &Gpu, inside: bool, geometry: bool) -> (App, Entity) {
    let mut app = App::new();
    let mut assets = VfxAssets::default();
    arena::add_assets(&mut assets).unwrap();
    let mut pool = Playback::default();
    arena::start(&mut pool, inside, 0);
    app.set_tick_rate(TickRate::new(60).unwrap())
        .add_gem(SceneGem)
        .add_gem(VfxGem)
        .add_gem(VfxViewGem)
        .insert_resource(assets)
        .insert_resource(pool)
        .insert_resource(arena::budget(inside))
        .insert_resource(VfxViewport(SIZE));
    if geometry {
        app.add_systems(Startup, arena::build);
    }
    Picture::set_up(&mut app, gpu);
    let eye = app
        .world_mut()
        .spawn((Camera::default(), Sector::ORIGIN, arena::camera(inside, 0.)))
        .id();
    app.run_ticks(0).unwrap();
    app.world_mut().resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
    (app, eye)
}

#[test]
fn moving_burst_and_battle_match_the_same_families_at_four_times_the_resolution() {
    let Some(gpu) = Gpu::for_test() else { return };
    for inside in [false, true] {
        // Only change the sampling density. Both worlds use the same logical
        // viewport to select particles. Exclude the range's thin railings.
        let (mut low, eye) = range_view(&gpu, inside, false);
        let (mut high, other) = range_view(&gpu, inside, false);
        let mut previous = None;
        for frame in 0..12 {
            let phase = (frame - 5_i32).max(0) as f32 * 0.08;
            for (app, camera) in [(&mut low, eye), (&mut high, other)] {
                app.run_ticks(1).unwrap();
                *app.world_mut().get_mut::<Transform>(camera).unwrap() =
                    arena::camera(inside, phase);
                let mut look = app.world_mut().resource_mut::<Look>();
                look.tone = Tone::Plain;
                look.edges = Edges::Off;
                look.exposure = 0.1;
            }
            let image = Picture::take(&mut low, SIZE);
            let large = Picture::take(&mut high, SIZE.map(|v| v * 4));
            for app in [&low, &high] {
                let time = app.world().resource::<FrameTime>();
                assert_eq!(app.world().resource::<TickTime>().tick, (frame + 1) as u64);
                assert_eq!((time.fraction, time.delta), (0., std::time::Duration::ZERO));
                assert_eq!(app.world().resource::<VfxStats>().running, 300);
            }
            assert!(image.pixels.iter().any(|p| p[0] > 16));
            assert!(large.pixels.iter().any(|p| p[0] > 16));
            eprint!("inside {inside} frame {frame} ");
            let current = errors(&image, &large);
            check_tiles(&current, previous.as_deref());
            previous = Some(current);
        }
    }
}

#[test]
fn the_range_clears_all_three_hundred_emitters_together() {
    let Some(gpu) = Gpu::for_test() else { return };
    let (mut app, _) = range_view(&gpu, false, true);
    app.run_ticks(8).unwrap();
    let active = Picture::take(&mut app, SIZE);
    let stats = app.world().resource::<VfxStats>();
    assert_eq!((stats.running, stats.dropped), (300, 0));
    let mut pool = app.world_mut().resource_mut::<Playback>();
    let handles: Vec<_> = pool.requests().map(|r| r.0).collect();
    for h in handles {
        assert!(pool.cancel(h));
    }
    let empty = Picture::take(&mut app, SIZE);
    assert_eq!(app.world().resource::<TickTime>().tick, 8);
    let changed = active
        .pixels
        .iter()
        .zip(&empty.pixels)
        .filter(|(a, b)| (0..3).any(|i| a[i].abs_diff(b[i]) > 4))
        .count();
    assert!(changed > 500, "only {changed} pixels changed");
    let stats = app.world().resource::<VfxStats>();
    assert_eq!((stats.groups, stats.dispatches, stats.running), (0, 0, 0));
    assert_eq!(empty, Picture::take(&mut app, SIZE));
}

/// Sparks behind dark glass are darker, and those in front of it are not.
#[test]
fn glass_tints_only_what_is_behind_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    let brightness = |glass_at: Option<f32>| {
        let (mut app, _) = setup(&gpu, VfxAsset::from_bytes(ID, EMBERS).unwrap());
        app.insert_resource(WaitsForKinds);
        if let Some(z) = glass_at {
            let mut scene = app.world_mut().resource_mut::<Scene>();
            let wgsl = "fn surface(at: Pixel) -> Surface {
                var out: Surface;
                out.normal = at.normal;
                out.roughness = 1.0;
                out.opacity = 1.0;
                out.through = vec3f(0.26, 0.6, 0.1);
                return out;
            }";
            let kind = scene.add_kind(Kind {
                name: "glass".into(),
                wgsl: wgsl.into(),
                see_through: true,
                ..Kind::default()
            });
            let material = scene.add_material(Material {
                kind: kind.unwrap(),
                ..Material::default()
            });
            let pane = Mesh::cuboid(Vec3::new(20.0, 20.0, 0.01), material);
            let pane = scene.add_mesh(&pane).unwrap();
            let place = Transform::at(Vec3::new(0.0, 0.0, z));
            app.world_mut().spawn((MeshInstance(pane), place));
        }
        // What is only the light that the glass itself mirrors does not count.
        let sun = Sun {
            color: [0.0; 3],
            ambient: [0.0; 3],
            ..Sun::default()
        };
        app.insert_resource(sun);
        app.world_mut().resource_mut::<Look>().exposure = 0.3;
        let mut picture = Picture::take(&mut app, SIZE);
        for _ in 0..12 {
            app.run_ticks(1).unwrap();
            picture = Picture::take(&mut app, SIZE);
        }
        picture.pixels.iter().map(|p| linear(*p)).sum::<Vec3>()
    };
    let alone = brightness(None);
    let behind = brightness(Some(4.0));
    let before = brightness(Some(-4.0));
    // Only what the embers have: they are red with some green.
    for (channel, through) in [(0, 0.25), (1, 0.576)] {
        let [alone, behind, before] = [alone, behind, before].map(|light| light[channel]);
        assert!(alone > 0.0);
        assert!((before / alone - 1.0).abs() < 0.05, "{before} {alone}");
        assert!((behind / alone - through).abs() < 0.08, "{behind} {alone}");
    }
}
