use std::path::Path;

use ae_app::App;
use ae_render::{MeshInstance, Scene, SceneGem};
use ae_scene::{Part, SHAPE, SceneFile, Shown, Value, show};

use crate::{Meshes, SceneFileGem};

fn app() -> App {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default()).add_gem(SceneGem);
    app.build().unwrap();
    app
}

#[test]
fn changing_a_colour_does_not_make_meshes_without_end() {
    let mut app = app();
    let world = app.world_mut();
    let mut file = SceneFile::default();
    let id = file.add("Box", None, vec![Part::new(SHAPE)]);
    file.add("Other", None, vec![Part::new(SHAPE)]);
    for i in 0..50 {
        let color = Value::Vector([i as f32 / 50.0, 0.0, 0.0]);
        file.get_mut(id).unwrap().parts[0] = Part::new(SHAPE).with("color", color);
        show(world, &file, Path::new(""));
    }
    assert_eq!(world.resource::<Scene>().draw_count(), 2);
    let entity = world.resource::<Shown>().entity(id).unwrap();
    assert!(world.resource::<Meshes>().shape(entity).is_some());
}

#[test]
fn models_are_read_ahead() {
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../ae-editor/examples/project");
    let folder = std::env::temp_dir().join(format!("ae-ahead-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let mut file = SceneFile::default();
    for name in ["fern.glb", "knight.glb", "fern.glb"] {
        std::fs::copy(project.join("models").join(name), folder.join(name)).unwrap();
        let shape = Part::new(SHAPE)
            .with("form", Value::Text("Model".into()))
            .with("model", Value::Text(name.into()));
        file.add(name, None, vec![shape]);
    }
    file.write(folder.join("next.ascene")).unwrap();
    let mut app = app();
    show(app.world_mut(), &SceneFile::default(), &folder);
    ae_scene::load(app.world_mut(), "next.ascene");
    let start = std::time::Instant::now();
    while ae_scene::loaded(app.world(), "next.ascene").unwrap() < 1.0 {
        assert!(start.elapsed().as_secs() < 60);
        app.run_ticks(1).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let next = ae_scene::take_loaded(app.world_mut(), "next.ascene").unwrap();
    // The files are not needed any more.
    for name in ["fern.glb", "knight.glb"] {
        assert!(app.world().resource::<Meshes>().has(&folder.join(name)));
    }
    ae_scene::open(app.world_mut(), &next);
    let mut seen = app.world_mut().query::<&MeshInstance>();
    assert_eq!(seen.iter(app.world()).count(), 3);
    std::fs::remove_dir_all(folder).unwrap();
}
