//! Exercise the real sky, clouds, water and tone passes. Set AE_PICTURES to keep the frames.

use ae_gem_atmosphere_client::{Atmosphere, AtmosphereGem};
use ae_gem_clouds_client::{CloudGem, CloudQuality, Clouds};
use ae_gem_vfx_client::*;
use ae_gem_water_client::{WaterGem, WaterViewGem};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, SunShade};

#[test]
fn effects_are_visible_in_the_scene() {
    let Some(gpu) = Gpu::for_test() else { return };
    let id = EffectId(1);
    let sector = Sector::new(-1_000_000, 1_000_000);
    let setup = || {
        let mut app = App::new();
        let asset =
            VfxAsset::from_bytes(id, include_bytes!("../examples/assets/embers.avfx")).unwrap();
        app.add_gem(SceneGem)
            .add_gem(VfxGem)
            .add_gem(VfxViewGem)
            .add_gem(AtmosphereGem)
            .add_gem(CloudGem {
                quality: CloudQuality::Film,
            })
            .add_gem(WaterGem)
            .add_gem(WaterViewGem)
            .insert_resource(asset);
        Picture::set_up(&mut app, &gpu);
        let camera = app
            .world_mut()
            .spawn((Camera::default(), sector, Transform::IDENTITY))
            .id();
        app.run_ticks(2).unwrap();
        let world = app.world_mut();
        world.resource_mut::<FrameTime>().delta = std::time::Duration::ZERO;
        world.resource_mut::<Atmosphere>().adapt = 0.;
        (app, camera)
    };
    // Match cloud history and exposure across both renders.
    let (mut app, camera) = setup();
    let (mut background, other) = setup();
    let morning = Vec3::new(0.5, 0.55, -0.3);
    let size = [640, 360];
    for (name, sun, eye, distance) in [
        ("day", morning, 2.0, 6.),
        ("night", -Vec3::Y, 2., 6.),
        ("sun", Vec3::new(0.03, 0.05, -1.), 2., 6.),
        ("water", morning, 4., 5.),
        ("inside", morning, 2., 0.12),
        ("haze", morning, 2., 120.),
    ] {
        let at = Vec3::new(0., 2., 0.);
        for (scene, camera) in [(&mut app, camera), (&mut background, other)] {
            let world = scene.world_mut();
            let place = Vec3::new(0., eye, distance);
            *world.get_mut::<Transform>(camera).unwrap() = Transform::at(place).looking_at(at);
            world.get_mut::<Camera>(camera).unwrap().fov_y = if name == "haze" {
                0.04
            } else {
                Camera::default().fov_y
            };
            world.resource_mut::<Sun>().direction = sun;
            world.resource_mut::<Atmosphere>().haze = if name == "haze" { 100. } else { 2. };
            *world.resource_mut::<Clouds>() = if name == "sun" {
                Clouds::CLEAR
            } else {
                Clouds::BROKEN
            };
        }
        let world = app.world_mut();
        let start = Start {
            id,
            at: Position::new(sector, at),
            tick: 0,
        };
        assert!(world.resource_mut::<Playback>().play(start));
        let picture = Picture::take(&mut app, size);
        let world = app.world_mut();
        assert_eq!(world.resource::<SunShade>().area.is_some(), name != "sun");
        assert_eq!(world.resource::<VfxStats>().running, 1);
        world.resource_mut::<Playback>().stop();
        let empty = Picture::take(&mut background, size);
        assert_eq!(background.world().resource::<VfxStats>().running, 0);
        let clock = |app: &App| {
            let frame = app.world().resource::<FrameTime>();
            (
                app.world().resource::<TickTime>().tick,
                frame.fraction,
                frame.delta,
            )
        };
        assert_eq!(clock(&app), clock(&background));
        let changed = picture
            .pixels
            .iter()
            .zip(&empty.pixels)
            .enumerate()
            .filter(|(index, (a, b))| {
                let x = *index as u32 % size[0];
                let y = *index as u32 / size[0];
                x.abs_diff(size[0] / 2) < size[0] / 4
                    && y.abs_diff(size[1] / 2) < size[1] / 4
                    && (0..3).any(|i| a[i].abs_diff(b[i]) > 4)
            })
            .count();
        assert!(changed > 10, "{name} changed only {changed} pixels");
        if let Some(dir) = std::env::var_os("AE_PICTURES") {
            let path = std::path::PathBuf::from(dir);
            std::fs::create_dir_all(&path).unwrap();
            picture.save(path.join(format!("vfx-{name}.png"))).unwrap();
            empty
                .save(path.join(format!("vfx-{name}-empty.png")))
                .unwrap();
        }
    }
}
