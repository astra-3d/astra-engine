//! A face changes in the picture, and only where it should.

use std::path::Path;
use std::time::Duration;

use ae_gem_animation_client::{ANIMATION, AnimationClientGem, Face};
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Screen};
use astra_engine_client::scene::{
    CAMERA, Part, Place, SHAPE, SUN, SceneFile, SceneFileGem, Value, show,
};

const SIZE: [u32; 2] = [256, 256];

/// The head from ahead, after some frames.
fn picture(app: &mut App) -> Vec<[u8; 4]> {
    let mut last = Vec::new();
    for _ in 0..30 {
        app.frame(Duration::from_secs_f64(1.0 / 60.0));
        last = Picture::take(app, SIZE).pixels;
    }
    last
}

/// How many pixels differ in the upper and in the lower half.
fn differ(a: &[[u8; 4]], b: &[[u8; 4]]) -> [usize; 2] {
    let half = a.len() / 2;
    let far = |i: &usize| a[*i].iter().zip(b[*i]).any(|(a, b)| a.abs_diff(b) > 24);
    [0..half, half..a.len()].map(|pixels| pixels.filter(far).count())
}

#[test]
fn a_mouth_opens_and_closes_again() {
    let Ok(gpu) = Gpu::headless() else {
        return;
    };
    let mut app = App::new();
    app.add_gem(SceneFileGem::default())
        .add_gem(SceneGem)
        .add_gem(AnimationClientGem)
        .set_tick_rate(TickRate::new(60).unwrap());
    Picture::set_up(&mut app, &gpu);
    let text = |text: &str| Value::Text(text.into());
    let mut scene = SceneFile::default();
    let camera = scene.add("Camera", None, vec![Part::new(CAMERA)]);
    scene.get_mut(camera).unwrap().place = Place {
        rotation: [0.0, 180.0, 0.0],
        ..Place::at([0.0, 0.2, -0.6])
    };
    let sun = scene.add("Sun", None, vec![Part::new(SUN)]);
    scene.get_mut(sun).unwrap().place.rotation = [-30.0, 160.0, 0.0];
    let shape = Part::new(SHAPE)
        .with("form", text("Model"))
        .with("model", text("models/head.glb"));
    scene.add("Head", None, vec![shape, Part::new(ANIMATION)]);
    app.run_ticks(0).unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"));
    let folder = folder.join("../../../crates/ae-editor/examples/project");
    show(app.world_mut(), &scene, &folder);
    app.world_mut().insert_resource(Screen::of(SIZE));
    picture(&mut app);
    let change = |app: &mut App, change: &dyn Fn(&mut Face)| {
        let mut faces = app.world_mut().query::<&mut Face>();
        let mut face = faces.single_mut(app.world_mut()).unwrap();
        change(&mut face);
        assert!(face.is_watched());
    };
    change(&mut app, &|face| _ = face.set_blinks(None));
    let calm = picture(&mut app);
    change(&mut app, &|face| assert!(face.set("jawOpen", 1.0, 0.1)));
    let open = picture(&mut app);
    let [above, below] = differ(&calm, &open);
    assert!(below > 300 && above < below / 5, "{above} {below}");
    change(&mut app, &|face| face.free("jawOpen", 0.1));
    let closed = picture(&mut app);
    assert_eq!(differ(&calm, &closed), [0, 0]);
}
