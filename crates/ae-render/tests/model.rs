//! Models from glTF files, from the file to the picture.

use std::path::PathBuf;

use ae_app::App;
use ae_render::{
    Camera, Detail, Gpu, Look, MeshInstance, Model, ModelError, Picture, Scene, SceneGem, Sun, Tone,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

/// Writes a `.glb` file: a square from -1 to 1 facing z, without normals. `nodes` and
/// `materials` are parts of its JSON.
fn file(directory: &tempfile::TempDir, nodes: &str, materials: &str, indices: [u16; 6]) -> PathBuf {
    let mut data = Vec::new();
    for corner in [
        [-1.0, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0_f32],
    ] {
        data.extend(corner.iter().flat_map(|v| v.to_le_bytes()));
    }
    data.extend(indices.iter().flat_map(|i| i.to_le_bytes()));
    let mut json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":{nodes},"materials":{materials},
        "meshes":[
          {{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":0}}]}},
          {{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1,"material":1}}]}}],
        "accessors":[
          {{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
          {{"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"}}],
        "bufferViews":[
          {{"buffer":0,"byteOffset":0,"byteLength":48}},
          {{"buffer":0,"byteOffset":48,"byteLength":12}}],
        "buffers":[{{"byteLength":{}}}]}}"#,
        data.len()
    );
    while json.len() % 4 != 0 {
        json.push(' ');
    }
    let mut glb = b"glTF".to_vec();
    let total = 12 + 8 + json.len() + 8 + data.len();
    for number in [2, total as u32, json.len() as u32] {
        glb.extend(number.to_le_bytes());
    }
    glb.extend(b"JSON");
    glb.extend(json.as_bytes());
    glb.extend((data.len() as u32).to_le_bytes());
    glb.extend(b"BIN\0");
    glb.extend(data);
    let path = directory.path().join("model.glb");
    std::fs::write(&path, glb).unwrap();
    path
}

const SQUARE: [u16; 6] = [0, 1, 2, 0, 2, 3];

/// Red and blue, both dull.
const MATERIALS: &str = r#"[
    {"pbrMetallicRoughness":{"baseColorFactor":[1,0,0,1],"metallicFactor":0}},
    {"pbrMetallicRoughness":{"baseColorFactor":[0,0,1,1],"metallicFactor":0}}]"#;

/// The first node moves its children up by 1. One child is to the left; the other is
/// mirrored to the right.
const NODES: &str = r#"[
    {"children":[1,2],"translation":[0,1,0]},
    {"mesh":0,"translation":[-2,0,0]},
    {"mesh":1,"translation":[2,0,0],"scale":[-1,1,1]}]"#;

#[test]
fn nodes_become_one_mesh_in_the_right_places() {
    let Some(gpu) = Gpu::for_test() else { return };
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(file(&directory, NODES, MATERIALS, SQUARE)).unwrap();
    assert_eq!(model.mesh().primitives.len(), 2);

    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, &gpu);
    // Exact colours.
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Sun::default()
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = scene.add_model(model).unwrap();
    let world = app.world_mut();
    world.spawn((MeshInstance(mesh), Transform::IDENTITY));
    world.spawn((
        Camera {
            fov_y: 90_f32.to_radians(),
            ..Camera::default()
        },
        Transform::at(Vec3::Z * 4.0),
    ));
    // At a distance of 4, 8 metres fit into 80 pixels.
    let picture = Picture::take(&mut app, [80, 80]);
    assert_eq!(picture.at(20, 30), [255, 0, 0, 255]);
    // Drawn although it is mirrored, so its front is still the front.
    assert_eq!(picture.at(60, 30), [0, 0, 255, 255]);
    for empty in [(40, 30), (20, 45), (60, 15)] {
        assert_eq!(picture.at(empty.0, empty.1)[3], 0, "{empty:?}");
    }
}

#[test]
fn missing_normals_are_made_flat_and_follow_mirrors() {
    let directory = tempfile::tempdir().unwrap();
    let model = Model::read(file(&directory, NODES, MATERIALS, SQUARE)).unwrap();
    // Two squares of two triangles that share no corners.
    assert_eq!(model.mesh().vertices.len(), 12);
    let mesh = model.mesh();
    assert!(mesh.vertices.iter().all(|v| v.normal == [0.0, 0.0, 1.0]));
    for corners in mesh.primitives.iter().flat_map(|p| p.indices.chunks(3)) {
        let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(mesh.vertices[corners[i] as usize].position));
        assert!((b - a).cross(c - a).z > 0.0);
    }
}

#[test]
fn damaged_files_are_errors() {
    let directory = tempfile::tempdir().unwrap();
    let circle = r#"[{"mesh":0,"children":[1]},{"children":[0]},{}]"#;
    let read = Model::read(file(&directory, circle, MATERIALS, SQUARE));
    assert!(matches!(read, Err(ModelError::Damaged(_))), "{read:?}");

    let read = Model::read(file(&directory, NODES, MATERIALS, [0, 1, 2, 0, 2, 9]));
    assert!(matches!(read, Err(ModelError::Mesh(_))), "{read:?}");

    let path = directory.path().join("model.glb");
    std::fs::write(&path, b"glTF and then nothing useful").unwrap();
    assert!(matches!(Model::read(&path), Err(ModelError::Read(_))));
    let nothing = directory.path().join("nothing.glb");
    assert!(matches!(Model::read(nothing), Err(ModelError::Read(_))));
}

/// The colour of the middle of the picture, close by and far away, but large enough to see.
fn near_and_far(gpu: &Gpu, model: Model) -> [[u8; 4]; 2] {
    [4.0, 200.0].map(|distance| {
        let mut app = App::new();
        app.add_gem(SceneGem);
        Picture::set_up(&mut app, gpu);
        app.insert_resource(Sun {
            color: [0.0; 3],
            ambient: [1.0; 3],
            ..Sun::default()
        });
        let world = app.world_mut();
        let mesh = world.resource_mut::<Scene>().add_model(model.clone());
        world.spawn((MeshInstance(mesh.unwrap()), Transform::IDENTITY));
        world.spawn((Camera::default(), Transform::at(Vec3::Z * distance)));
        Picture::take(&mut app, [255, 255]).at(127, 127)
    })
}

fn is_red(color: [u8; 4]) -> bool {
    color[0] > color[2]
}

#[test]
fn levels_of_a_file_are_drawn_one_at_a_time() {
    let Some(gpu) = Gpu::for_test() else { return };
    // By name, by the names of nodes above, and by the extension: beside it and in it.
    let files = [
        r#"[{"children":[2,1]},{"name":"Tree_LOD0","mesh":0},{"name":"Tree_LOD1","mesh":1}]"#,
        r#"[{"children":[3,1]},{"name":"LOD0","children":[2]},{"mesh":0},
            {"name":"LOD2","children":[4]},{"mesh":1}]"#,
        r#"[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[1]}}},{"mesh":1}]"#,
        r#"[{"children":[1,2]},{"mesh":0,"extensions":{"MSFT_lod":{"ids":[2]}}},{"mesh":1}]"#,
    ];
    for nodes in files {
        let directory = tempfile::tempdir().unwrap();
        let model = Model::read(file(&directory, nodes, MATERIALS, SQUARE)).unwrap();
        assert_eq!(model.own_levels(), 1, "{nodes}");
        // What touches it is the mesh with all triangles.
        assert_eq!(model.mesh().primitives.len(), 1);
        assert_eq!(model.mesh().vertices.len(), 6);
        for (detail, far_is_red) in [
            (Detail::Auto, false),
            (Detail::Own, false),
            (Detail::Made, true),
            (Detail::Full, true),
        ] {
            let [near, far] = near_and_far(&gpu, model.clone().with_detail(detail));
            assert!(is_red(near), "{nodes} {detail:?} {near:?}");
            assert_eq!(is_red(far), far_is_red, "{nodes} {detail:?} {far:?}");
        }
    }
}

#[test]
fn what_has_no_levels_stays_and_many_levels_fit() {
    let directory = tempfile::tempdir().unwrap();
    let nodes = r#"[{"children":[1,2,3]},{"name":"A_LOD0","mesh":0},{"name":"A_LOD1","mesh":0},
        {"name":"Sword","mesh":1}]"#;
    let model = Model::read(file(&directory, nodes, MATERIALS, SQUARE)).unwrap();
    assert_eq!(model.own_levels(), 1);
    assert_eq!(model.mesh().primitives.len(), 2);
    let names = (0..9).map(|i| format!(r#"{{"name":"A_LOD{i}","mesh":{}}}"#, i % 2));
    let names: Vec<_> = names.collect();
    let nodes = format!(
        r#"[{{"children":[1,2,3,4,5,6,7,8,9]}},{}]"#,
        names.join(",")
    );
    let model = Model::read(file(&directory, &nodes, MATERIALS, SQUARE)).unwrap();
    assert_eq!(model.own_levels(), 4);
    assert_eq!(model.mesh().primitives.len(), 1);
    // Numbers that lead nowhere, and circles.
    for nodes in [
        r#"[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[7]}}}]"#,
        r#"[{"mesh":0,"extensions":{"MSFT_lod":{"ids":[1]}}},
            {"mesh":1,"extensions":{"MSFT_lod":{"ids":[0]}}}]"#,
    ] {
        let read = Model::read(file(&directory, nodes, MATERIALS, SQUARE));
        assert!(!matches!(read, Err(ModelError::Read(_))), "{read:?}");
    }
}
