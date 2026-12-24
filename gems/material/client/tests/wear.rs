//! Things in scenes get the materials of files.

use std::path::Path;
use std::time::{Duration, SystemTime};

use ae_gem_material_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{
    Look as Grade, MaterialId, Picture, SceneGem, Tone, WaitsForKinds,
};
use astra_engine_client::scene::{SceneFile, SceneFileGem};

const SIZE: [u32; 2] = [96, 32];

/// Own light in the parameter "Glow", which is red, times the parameter "Strength" and a picture.
fn glow() -> Graph {
    let text = |text: &str| Value::Text(text.into());
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    let glow = graph.add("own-color");
    graph.set(glow, "name", text("Glow"));
    graph.set(glow, "value", Value::Numbers(vec![1.0, 0.0, 0.0]));
    let strength = graph.add("own-number");
    graph.set(strength, "name", text("Strength"));
    graph.set(strength, "value", Value::Number(1.0));
    let picture = graph.add("own-texture");
    graph.set(picture, "name", text("Picture"));
    let sample = graph.add("sample");
    graph.link((picture, "out"), (sample, "texture"));
    let [a, b] = [(); 2].map(|()| graph.add("multiply"));
    graph.link((glow, "out"), (a, "a"));
    graph.link((strength, "out"), (a, "b"));
    graph.link((a, "out"), (b, "a"));
    graph.link((sample, "color"), (b, "b"));
    graph.link((b, "out"), (surface, "light"));
    graph.set(surface, "color", Value::Number(0.0));
    graph
}

/// Writes a file that is newer than every one before.
fn write(folder: &Path, name: &str, text: &str, version: u64) {
    let path = folder.join(name);
    std::fs::write(&path, text).unwrap();
    let time = SystemTime::now() + Duration::from_secs(version * 10);
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

/// Three boxes of a scene with these materials.
fn app(gpu: &Gpu, folder: &Path, files: [&str; 3]) -> (App, [Entity; 3]) {
    let mut app = App::new();
    app.add_gem(SceneFileGem::default());
    if !app.world().contains_resource::<Scene>() {
        app.add_gem(SceneGem);
    }
    app.add_gem(MaterialGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(WaitsForKinds);
    app.insert_resource(Grade {
        tone: Tone::Plain,
        ..Grade::default()
    });
    let world = app.world_mut();
    let file = SceneFile::default();
    astra_engine_client::scene::show(world, &file, folder);
    world.insert_resource(astra_engine_client::render::Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Default::default()
    });
    let mesh = Mesh::cuboid(Vec3::splat(1.5), MaterialId::default());
    let mesh = world.resource_mut::<Scene>().add_mesh(&mesh).unwrap();
    let mut x = -4.0;
    let boxes = files.map(|file| {
        x += 2.0;
        let wears = Wears {
            file: file.into(),
            parts: Vec::new(),
        };
        let place = Transform::at(Vec3::new(x, 0.0, -4.0));
        world.spawn((MeshInstance(mesh), place, wears)).id()
    });
    world.spawn((Camera::default(), Transform::IDENTITY));
    (app, boxes)
}

fn seen(app: &mut App) -> [[u8; 3]; 3] {
    app.world_mut().run_schedule(Update);
    let picture = Picture::take(app, SIZE);
    [25, 48, 71].map(|x| {
        let [r, g, b, _] = picture.pixels[(16 * SIZE[0] + x) as usize];
        [r, g, b]
    })
}

/// So long that every file was looked at.
fn wait(app: &mut App) {
    for _ in 0..100 {
        app.world_mut().run_schedule(Update);
    }
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

const GREEN_LOOK: &str = r#"{"from":"glow.amaterial","values":{"Glow":[0,1,0]}}"#;

#[test]
fn files_become_materials_and_changes_are_seen() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    write(folder, "glow.amaterial", &glow().to_json(), 0);
    write(folder, "green.amaterial", GREEN_LOOK, 0);
    let files = ["glow.amaterial", "green.amaterial", ""];
    let (mut app, boxes) = app(&gpu, folder, files);
    assert_eq!(seen(&mut app), [RED, GREEN, WHITE]);
    let materials = app.world().resource::<Materials>();
    assert_eq!(materials.parameters("green.amaterial").len(), 3);

    // Another value in a file, and a file that breaks and is mended.
    let blue = GREEN_LOOK.replace("[0,1,0]", "[0,0,1]");
    write(folder, "green.amaterial", &blue, 1);
    wait(&mut app);
    assert_eq!(seen(&mut app), [RED, BLUE, WHITE]);
    write(folder, "glow.amaterial", "{", 2);
    wait(&mut app);
    assert_eq!(seen(&mut app), [RED, BLUE, WHITE]);
    let mistake = |app: &App| {
        let materials = app.world().resource::<Materials>();
        materials.mistake("glow.amaterial").cloned()
    };
    assert!(mistake(&app).is_some());
    let mut other = glow();
    other.set(2, "value", Value::Numbers(vec![1.0; 3]));
    write(folder, "glow.amaterial", &other.to_json(), 3);
    wait(&mut app);
    assert_eq!(seen(&mut app), [WHITE, BLUE, WHITE]);
    assert_eq!(mistake(&app), None);

    // Without the component, everything is as before.
    let world = app.world_mut();
    world.entity_mut(boxes[1]).remove::<Wears>();
    let mut last = world.get_mut::<Wears>(boxes[2]).unwrap();
    last.parts = vec!["green.amaterial".into()];
    assert_eq!(seen(&mut app), [WHITE, WHITE, BLUE]);
}

#[test]
fn a_graph_that_is_edited_is_seen_before_it_is_saved() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    // Green by a number that is in the graph itself and in no parameter.
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    graph.set(surface, "color", Value::Number(0.0));
    let light = graph.add("direction");
    graph.set(light, "value", [0.0, 1.0, 0.0].into());
    graph.link((light, "out"), (surface, "light"));
    write(folder, "glow.amaterial", &graph.to_json(), 0);
    let (mut app, _) = app(&gpu, folder, ["glow.amaterial"; 3]);
    assert_eq!(seen(&mut app), [GREEN; 3]);
    let change = |app: &mut App, graph: &Graph| {
        let contents = Contents::Graph(graph.clone());
        let world = app.world_mut();
        world.resource_scope(|world, mut materials: Mut<Materials>| {
            let mut scene = world.resource_mut::<Scene>();
            materials.change(&mut scene, "glow.amaterial", &contents);
            materials.change(&mut scene, "unknown.amaterial", &contents);
        });
    };
    for (color, wanted) in [([0.0, 0.0, 1.0], BLUE), ([1.0, 0.0, 0.0], RED)] {
        graph.set(light, "value", color.into());
        change(&mut app, &graph);
        assert_eq!(seen(&mut app), [wanted; 3]);
    }
    // A parameter and a node more, then without the link, so that the input has its own number.
    let own = graph.add("own-color");
    graph.set(own, "name", "Own".into());
    graph.set(own, "value", [0.0, 1.0, 0.0].into());
    let sum = graph.add("add");
    graph.link((own, "out"), (sum, "a"));
    graph.link((light, "out"), (sum, "b"));
    graph.link((sum, "out"), (surface, "light"));
    change(&mut app, &graph);
    assert_eq!(seen(&mut app), [[255, 255, 0]; 3]);
    graph.links.clear();
    graph.set(surface, "light", [0.0, 0.0, 1.0].into());
    change(&mut app, &graph);
    assert_eq!(seen(&mut app), [BLUE; 3]);
    // The file has the last word.
    graph.set(surface, "light", [1.0, 0.0, 0.0].into());
    write(folder, "glow.amaterial", &graph.to_json(), 1);
    wait(&mut app);
    assert_eq!(seen(&mut app), [RED; 3]);
}

#[test]
fn one_thing_can_have_values_of_its_own() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    write(folder, "glow.amaterial", &glow().to_json(), 0);
    let (mut app, boxes) = app(&gpu, folder, ["glow.amaterial"; 3]);
    assert_eq!(seen(&mut app), [RED, RED, RED]);
    let set = |app: &mut App, value: Value| {
        let own = OwnValues([("Glow".to_owned(), value)].into());
        app.world_mut().entity_mut(boxes[1]).insert(own);
    };
    for (value, color) in [([0.0, 1.0, 0.0], GREEN), ([0.0, 0.0, 1.0], BLUE)] {
        set(&mut app, value.into());
        assert_eq!(seen(&mut app), [RED, color, RED]);
    }
    // A value that does not fit is as if it were not there.
    set(&mut app, "red".into());
    assert_eq!(seen(&mut app), [RED, RED, RED]);
    // Changing the file keeps the values of single things.
    set(&mut app, [0.0, 1.0, 0.0].into());
    let mut other = glow();
    other.set(2, "value", Value::Numbers(vec![1.0; 3]));
    write(folder, "glow.amaterial", &other.to_json(), 1);
    wait(&mut app);
    assert_eq!(seen(&mut app), [WHITE, GREEN, WHITE]);
    app.world_mut().entity_mut(boxes[1]).despawn();
    assert_eq!(seen(&mut app), [WHITE, BLACK, WHITE]);
}

#[test]
fn pictures_are_read_and_read_again() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let picture = |color: [u8; 3], version| {
        let mut data = Vec::new();
        let mut encoder = png::Encoder::new(&mut data, 1, 1);
        encoder.set_color(png::ColorType::Rgb);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&color).unwrap();
        writer.finish().unwrap();
        write(folder, "one.png", "", version);
        let path = folder.join("one.png");
        let time = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::fs::write(&path, data).unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(time).unwrap();
    };
    picture(GREEN, 0);
    write(folder, "glow.amaterial", &glow().to_json(), 0);
    let look = r#"{"from":"glow.amaterial","values":{"Glow":1,"Picture":"one.png"}}"#;
    write(folder, "one.amaterial", look, 0);
    let missing = look.replace("one.png", "none.png");
    write(folder, "none.amaterial", &missing, 0);
    let files = ["one.amaterial", "none.amaterial", "nowhere.amaterial"];
    let (mut app, _) = app(&gpu, folder, files);
    // Without its picture it is white, and without its file it is plain.
    assert_eq!(seen(&mut app), [GREEN, WHITE, WHITE]);
    picture(BLUE, 1);
    wait(&mut app);
    assert_eq!(seen(&mut app), [BLUE, WHITE, WHITE]);
}

#[test]
fn looks_that_lead_in_a_circle_are_refused() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    write(folder, "a.amaterial", r#"{"from":"b.amaterial"}"#, 0);
    write(folder, "b.amaterial", r#"{"from":"a.amaterial"}"#, 0);
    let (mut app, _) = app(&gpu, folder, ["a.amaterial"; 3]);
    assert_eq!(seen(&mut app), [WHITE; 3]);
    let materials = app.world().resource::<Materials>();
    assert!(materials.mistake("a.amaterial").is_some());
}

/// A surface that sends out what a node with a file gives.
fn shining(kind: &str, file: &str, output: &str) -> String {
    let mut graph = Graph::default();
    let surface = graph.add("surface");
    graph.set(surface, "color", 0.0.into());
    let node = graph.add(kind);
    graph.set(node, "file", file.into());
    graph.link((node, output), (surface, "light"));
    graph.to_json()
}

#[test]
fn files_that_graphs_use_are_watched_and_gems_bring_their_own() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let folder = folder.path();
    let code = "fn light() -> vec3f { return vec3f(1.0, 0.0, 0.0); }";
    let part = |color: [f32; 3]| {
        let mut graph = Graph::default();
        let light = graph.add("direction");
        graph.set(light, "value", color.into());
        let out = graph.add("output");
        graph.set(out, "name", "Light".into());
        graph.link((light, "out"), (out, "a"));
        graph
    };
    let green = part([0.0, 1.0, 0.0]);
    write(folder, "light.wgsl", code, 0);
    write(folder, "part.amaterial", &green.to_json(), 0);
    let file = |name: &str, text: String| write(folder, name, &text, 0);
    file("a.amaterial", shining("code", "light.wgsl", "out"));
    file("b.amaterial", shining("part", "part.amaterial", "Light"));
    file("c.amaterial", shining("code", "lamps/blue.wgsl", "out"));
    let files = ["a.amaterial", "b.amaterial", "c.amaterial"];
    let (mut app, _) = app(&gpu, folder, files);
    let blue = "fn blue() -> vec3f { return vec3f(0.0, 0.0, 1.0); }";
    app.world_mut()
        .resource_mut::<Materials>()
        .give("lamps/blue.wgsl", blue);
    assert_eq!(seen(&mut app), [RED, GREEN, BLUE]);

    write(
        folder,
        "light.wgsl",
        &code.replace("1.0, 0.0", "0.0, 1.0"),
        1,
    );
    wait(&mut app);
    assert_eq!(seen(&mut app), [GREEN, GREEN, BLUE]);
    // A mistake leaves what worked.
    write(folder, "light.wgsl", "fn light() -> vec3f { return 1; }", 2);
    wait(&mut app);
    assert_eq!(seen(&mut app), [GREEN, GREEN, BLUE]);
    let materials = app.world().resource::<Materials>();
    let mistake = materials.mistake("a.amaterial").unwrap();
    assert!(mistake.text.contains("light.wgsl: line 1"), "{mistake}");
    // Somebody edits the inner graph.
    app.world_mut()
        .resource_scope(|world, mut materials: Mut<Materials>| {
            let red = Contents::Graph(part([1.0, 0.0, 0.0]));
            let mut scene = world.resource_mut::<Scene>();
            materials.change(&mut scene, "part.amaterial", &red);
        });
    assert_eq!(seen(&mut app), [GREEN, RED, BLUE]);
}
