//! The picture is taken by the cameras of a film.

use std::sync::Arc;
use std::time::Duration;

use ae_gem_animation_client::{AnimationClientGem, How, Key};
use ae_gem_audio_client::{AudioClientGem, Speaker};
use ae_gem_film_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::scene::SceneFileGem;

fn camera(name: &str, x: f32) -> FilmCamera {
    let key = |at: f32, z: f32| Key {
        at,
        to: Vec3::new(x, 0.0, z),
        how: How::Even,
    };
    FilmCamera {
        name: name.into(),
        place: vec![key(0.0, 0.0), key(4.0, 4.0)],
        ..FilmCamera::default()
    }
}

fn shot(at: f32, camera: &str, blend: f32) -> Shot {
    Shot {
        at,
        long: 1.0,
        camera: camera.into(),
        blend,
    }
}

#[test]
fn a_film_looks_through_its_cameras_and_gives_the_picture_back() {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(AnimationClientGem)
        .add_gem(AudioClientGem::silent())
        .add_gem(FilmClientGem)
        .init_resource::<Input>()
        .set_tick_rate(TickRate::new(50).unwrap());
    let own = Transform::at(Vec3::Y * 100.0);
    let game = app
        .world_mut()
        .spawn((Camera::default(), Sector::ORIGIN, own))
        .id();
    app.run_ticks(0).unwrap();
    let reel = Reel {
        seconds: 4.0,
        cameras: vec![camera("A", 0.0), camera("B", 10.0)],
        shots: vec![shot(0.0, "A", 0.0), shot(1.0, "B", 1.0), shot(3.0, "", 1.0)],
        sounds: vec![Noise {
            at: 1.0,
            long: 1.0,
            file: "sounds/coin.wav".into(),
            ..Noise::default()
        }],
        ..Reel::default()
    };
    let film = app.world_mut().spawn(Film::new(Arc::new(reel))).id();
    let mut at = |time: f32| {
        // It is seen a tick later than it is, as everything between two ticks.
        let is_before = |app: &App| {
            let film = app.world().get::<Film>(film);
            film.is_some_and(|f| f.time() < time + 0.02)
        };
        while is_before(&app) {
            app_step(&mut app);
        }
        let world = app.world_mut();
        assert_eq!(*world.get::<Transform>(game).unwrap(), own);
        let sounds = world.query::<&Speaker>().iter(world).count();
        let place = world
            .get::<Elsewhere>(game)
            .map(|e| e.transform.translation);
        (place, sounds)
    };
    let (place, sounds) = at(0.5);
    assert!(place.unwrap().distance(Vec3::Z * 0.5) < 0.03, "{place:?}");
    assert_eq!(sounds, 0);
    let (place, sounds) = at(1.5);
    let half = Vec3::new(5.0, 0.0, 1.5);
    assert!(place.unwrap().distance(half) < 0.4, "{place:?}");
    assert_eq!(sounds, 1);
    assert_eq!(at(2.5), (None, 0));
    let (place, _) = at(3.9);
    assert!(place.unwrap().distance(own.translation) < 5.0, "{place:?}");
    assert_eq!(at(9.0), (None, 0));
}

fn app_step(app: &mut App) {
    app.advance(Duration::from_millis(20));
    app.world_mut().run_schedule(Update);
}
