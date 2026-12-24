use std::path::Path;

use ae_app::App;
use ae_render::{Scene, SceneGem};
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
