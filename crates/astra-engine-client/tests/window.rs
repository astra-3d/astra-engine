//! Opens a real window, draws a scene into it and checks that frames reach the screen.
//!
//! Runs only with `AE_REQUIRE_WINDOW=1`, because not every machine has a screen. It has no
//! test harness, because macOS allows windows only on the main thread.

use astra_engine_client::prelude::*;

const FRAMES: u64 = 60;

fn place(mut commands: Commands, mut scene: ResMut<Scene>) -> Result {
    let cube = scene.add_mesh(&Mesh::cuboid(Vec3::ONE, Default::default()))?;
    for i in 0..10_000 {
        let place = Vec3::new((i % 100) as f32, 0.0, (i / 100) as f32) * 2.0;
        commands.spawn((MeshInstance(cube), Transform::at(place)));
    }
    commands.spawn((
        Camera::default(),
        Transform::at(Vec3::new(100.0, 50.0, 250.0)).looking_at(Vec3::new(100.0, 0.0, 100.0)),
    ));
    Ok(())
}

fn stop(time: Res<FrameTime>, mut exit: ResMut<ExitRequest>) {
    if time.frame >= FRAMES {
        exit.exit(AppExit::Success);
    }
}

fn main() {
    if !std::env::var("AE_REQUIRE_WINDOW").is_ok_and(|v| !v.is_empty()) {
        println!("skipping the window test: AE_REQUIRE_WINDOW is not set");
        return;
    }
    log::init();
    let mut app = App::new();
    app.add_gem(ClientGem::default())
        .add_systems(Startup, place)
        .add_systems(Update, stop);
    assert_eq!(app.run(), AppExit::Success);
    let gpu = app.world().resource::<Gpu>().summary();
    let shown = app.world().resource::<MainWindow>().presented_frames();
    println!("{shown} of {FRAMES} frames reached the window, with {gpu}");
    // Systems may skip frames while a window opens.
    assert!(shown >= FRAMES / 2);
}
