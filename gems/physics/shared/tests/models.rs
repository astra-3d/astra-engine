//! What something collides with is what is seen: the triangles that a server reads by itself are
//! those that the renderer draws from near.

use std::path::Path;

use ae_gem_physics::Triangles;
use astra_engine_client::render::Model;

/// Triangles in an order that does not depend on who has read them.
fn sorted(all: impl Iterator<Item = [[f32; 3]; 3]>) -> Vec<[[i64; 3]; 3]> {
    let round = |p: [f32; 3]| p.map(|v| (f64::from(v) * 1e4).round() as i64);
    let mut all: Vec<_> = all.map(|t| t.map(round)).collect();
    for triangle in &mut all {
        // The same corner first, and the same way round.
        let least = (0..3).min_by_key(|&i| triangle[i]).unwrap();
        triangle.rotate_left(least);
    }
    all.sort_unstable();
    all
}

fn is_same(path: &Path) -> usize {
    let own = Triangles::read(path).unwrap();
    let model = Model::read(path).unwrap();
    let mesh = model.mesh();
    let seen = mesh.primitives.iter().flat_map(|p| {
        let corners = p.indices.as_chunks::<3>().0.iter();
        corners.map(|t| t.map(|i| mesh.vertices[i as usize].position))
    });
    let met = own.corners.iter();
    let met = met.map(|t| t.map(|i| own.points[i as usize].into()));
    let (seen, met) = (sorted(seen), sorted(met));
    assert_eq!(seen.len(), met.len(), "{}", path.display());
    // Not `assert_eq`, which would print them all.
    assert!(seen == met, "{}", path.display());
    met.len()
}

#[test]
fn models_of_the_example_are_met_where_they_are_seen() {
    let folder = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/ae-editor/examples/project/models"
    );
    for name in ["boulder.glb", "mannequin.glb"] {
        assert!(is_same(&Path::new(folder).join(name)) > 100);
    }
}

#[test]
fn only_the_version_with_the_most_triangles_is_met() {
    let folder = tempfile::tempdir().unwrap();
    let mut data = Vec::new();
    for corner in [[0, 0, 0], [1, 0, 0], [1, 1, 0], [0, 1, 0]] {
        data.extend(corner.iter().flat_map(|&v| (v as f32).to_le_bytes()));
    }
    data.extend([0_u16, 1, 2, 0, 2, 3].iter().flat_map(|i| i.to_le_bytes()));
    std::fs::write(folder.path().join("data.bin"), data).unwrap();
    // Mesh 0 is a square, and mesh 1 is half of it.
    let json = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
        "extensionsUsed":["MSFT_lod"],
        "nodes":[
          {"children":[1,2,3,4,7],"translation":[0,1,0]},
          {"mesh":0,"name":"Rock_LOD0"},
          {"mesh":1,"name":"Rock_LOD1"},
          {"mesh":0,"translation":[5,0,0],"scale":[-1,2,1]},
          {"mesh":0,"translation":[9,0,0],"extensions":{"MSFT_lod":{"ids":[5]}},"children":[6]},
          {"mesh":1,"translation":[9,0,0]},
          {"mesh":1,"name":"Moss_LOD2","translation":[0,0,3]},
          {"children":[8,9],"rotation":[0,0.7071068,0,0.7071068]},
          {"mesh":1,"name":"LOD1"},
          {"mesh":0,"name":"LOD2"}],
        "meshes":[
          {"primitives":[{"attributes":{"POSITION":0},"indices":1}]},
          {"primitives":[{"attributes":{"POSITION":0},"indices":2}]}],
        "accessors":[
          {"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[0,0,0],"max":[1,1,0]},
          {"bufferView":1,"componentType":5123,"count":6,"type":"SCALAR"},
          {"bufferView":1,"componentType":5123,"count":3,"type":"SCALAR"}],
        "bufferViews":[
          {"buffer":0,"byteOffset":0,"byteLength":48},
          {"buffer":0,"byteOffset":48,"byteLength":12}],
        "buffers":[{"byteLength":60,"uri":"data.bin"}]}"#;
    let path = folder.path().join("versions.gltf");
    std::fs::write(&path, json).unwrap();
    // The rock, its mirrored twin, the one with a list of versions and its moss, and the last.
    assert_eq!(is_same(&path), 2 + 2 + 2 + 1 + 1);
    assert!(Triangles::read(folder.path().join("nothing.glb")).is_err());
}
