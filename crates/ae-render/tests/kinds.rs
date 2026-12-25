//! Kinds of materials: each thing is drawn with the shader of its own kind.

use ae_app::App;
use ae_render::{
    Camera, Detail, Gpu, Kind, KindId, Kinds, Look, Material, MaterialId, Mesh, MeshId,
    MeshInstance, Picture, Scene, SceneBuffers, SceneGem, SceneTime, Sun, Tone, WaitsForKinds,
};
use ae_world::glam::Vec3;
use ae_world::{Sector, Transform};

const SIZE: [u32; 2] = [96, 32];

/// Shows its first word as own light, and nothing else.
const GLOW: &str = "fn surface(at: Pixel) -> Surface {
    var out: Surface;
    out.light = own_color(at.material, 0u);
    out.normal = at.normal;
    out.roughness = 1.0;
    return out;
}";

fn kind(wgsl: &str) -> Kind {
    Kind {
        name: "test".into(),
        wgsl: wgsl.into(),
        ..Kind::default()
    }
}

fn bits(color: [f32; 3]) -> [u32; 3] {
    color.map(f32::to_bits)
}

/// Three things beside each other, with exact colours and only light from all sides.
fn app(gpu: &Gpu, make: impl FnOnce(&mut Scene) -> [MeshId; 3]) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(WaitsForKinds);
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app.insert_resource(Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Sun::default()
    });
    let meshes = make(&mut app.world_mut().resource_mut::<Scene>());
    let world = app.world_mut();
    for (mesh, x) in meshes.into_iter().zip([-1.0, 0.0, 1.0]) {
        let place = Transform::at(Vec3::new(x * 2.0, 0.0, -4.0));
        world.spawn((MeshInstance(mesh), place));
    }
    world.spawn((Camera::default(), Transform::IDENTITY));
    app
}

/// The colours in the middle of the three.
fn seen(app: &mut App) -> [[u8; 3]; 3] {
    let picture = Picture::take(app, SIZE);
    [25, 48, 71].map(|x| {
        let [r, g, b, _] = picture.pixels[(16 * SIZE[0] + x) as usize];
        [r, g, b]
    })
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255, 255, 255];
const BLACK: [u8; 3] = [0, 0, 0];

fn cube(scene: &mut Scene, material: MaterialId) -> MeshId {
    scene
        .add_mesh(&Mesh::cuboid(Vec3::splat(1.5), material))
        .unwrap()
}

fn of(kind: KindId) -> Material {
    Material {
        kind,
        ..Material::default()
    }
}

#[test]
fn everything_has_the_look_of_its_kind() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut made = None;
    let mut app = app(&gpu, |scene| {
        let glow = scene.add_kind(kind(GLOW)).unwrap();
        let plain = scene.add_material(Material {
            base_color: [0.0, 1.0, 0.0, 1.0],
            ..Material::default()
        });
        let [one, two] = [(); 2].map(|()| scene.add_material(of(glow)));
        scene.set_words(one, &bits([1.0, 0.0, 0.0]));
        scene.set_words(two, &bits([0.0, 0.0, 1.0]));
        made = Some((glow, plain, one));
        // The second one uses the triangles of the first.
        let first = cube(scene, one);
        [first, scene.dress(first, &[plain]), cube(scene, two)]
    });
    let (glow, plain, one) = made.unwrap();
    assert_eq!(seen(&mut app), [RED, GREEN, BLUE]);

    // One value of one material changes, and only that is sent.
    let sent = |app: &App| app.world().resource::<SceneBuffers>().bytes_sent();
    let before = sent(&app);
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_words(one, &bits([1.0, 1.0, 1.0]));
    assert_eq!(seen(&mut app), [WHITE, GREEN, BLUE]);
    assert_eq!(sent(&app) - before, 12);

    // A material gets another kind.
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_words(plain, &bits([1.0, 0.0, 0.0]));
    scene.set_material(plain, of(glow));
    assert_eq!(seen(&mut app), [WHITE, RED, BLUE]);

    // The kind changes for all of its materials.
    let other = GLOW.replace(
        "own_color(at.material, 0u)",
        "own_color(at.material, 0u).zxy",
    );
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_kind(glow, kind(&other));
    assert_eq!(seen(&mut app), [WHITE, GREEN, RED]);

    // One with a mistake leaves the picture as it is, and says what is wrong.
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_kind(glow, kind(&GLOW.replace("own_color", "no_color")));
    assert_eq!(seen(&mut app), [WHITE, GREEN, RED]);
    let mistake = |app: &App| {
        let kinds = app.world().resource::<Kinds>();
        kinds.mistake(glow).map(str::to_owned)
    };
    assert!(mistake(&app).unwrap().contains("no_color"));
    let mut scene = app.world_mut().resource_mut::<Scene>();
    scene.set_kind(glow, kind(GLOW));
    assert_eq!(seen(&mut app), [WHITE, RED, BLUE]);
    assert_eq!(mistake(&app), None);
}

/// The place in the world is the same wherever the sectors begin, and time goes on.
#[test]
fn a_kind_knows_the_place_and_the_time() {
    let Some(gpu) = Gpu::for_test() else { return };
    let wgsl = "fn surface(at: Pixel) -> Surface {
        var out: Surface;
        let here = abs(at.world.x - 2050.0) < 1.0 && abs(at.far - 3.25) < 0.3
            && dot(at.eye, at.normal) > 0.95;
        out.light = vec3f(f32(here), at.time / 10.0, 0.0);
        out.normal = at.normal;
        out.roughness = 1.0;
        return out;
    }";
    let mut app = app(&gpu, |scene| {
        let kind = scene.add_kind(kind(wgsl)).unwrap();
        let material = scene.add_material(of(kind));
        [cube(scene, material); 3]
    });
    let world = app.world_mut();
    let mut all = world.query::<(&mut Sector, &mut Transform)>();
    for (mut sector, mut place) in all.iter_mut(world) {
        // 2,050 m along x, from two sectors on.
        *sector = Sector::new(2, 0);
        place.translation.x += 2.0;
    }
    world.resource_mut::<SceneTime>().now = std::time::Duration::from_secs(10);
    assert_eq!(seen(&mut app), [GREEN, [255, 255, 0], GREEN]);
}

#[test]
fn many_values_that_come_and_go_stay_apart() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut made = Vec::new();
    let mut app = app(&gpu, |scene| {
        let glow = scene.add_kind(kind(GLOW)).unwrap();
        made = (0..3).map(|_| scene.add_material(of(glow))).collect();
        let meshes = [0, 1, 2].map(|i| cube(scene, made[i]));
        // More and more words each time, so that old places are given up often.
        for count in 3..80 {
            for (i, material) in made.iter().enumerate() {
                let mut words = vec![0; count];
                words[i] = 1.0_f32.to_bits();
                scene.set_words(*material, &words);
            }
        }
        meshes
    });
    assert_eq!(seen(&mut app), [RED, GREEN, BLUE]);
}

/// A mesh with cells whose two halves have different kinds.
#[test]
fn regolith_meshes_have_kinds_too() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, |scene| {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("two.gltf");
        std::fs::write(&path, two_halves()).unwrap();
        let model = ae_render::Model::read(&path).unwrap();
        let mesh = scene
            .add_model(model.with_detail(Detail::Regolith))
            .unwrap();
        let glow = scene.add_kind(kind(GLOW)).unwrap();
        let other = GLOW.replace("own_color(at.material, 0u)", "vec3f(0.0, 0.0, 1.0)");
        let other = scene.add_kind(kind(&other)).unwrap();
        let red = scene.add_material(of(glow));
        scene.set_words(red, &bits([1.0, 0.0, 0.0]));
        let blue = scene.add_material(of(other));
        let green = scene.add_material(Material {
            base_color: [0.0, 1.0, 0.0, 1.0],
            ..Material::default()
        });
        [
            scene.dress(mesh, &[red, blue]),
            scene.dress(mesh, &[green]),
            scene.dress(mesh, &[blue, green]),
        ]
    });
    for _ in 0..3 {
        let picture = Picture::take(&mut app, SIZE);
        // The left and the right half of each.
        let colors = [24, 33, 43, 53, 63, 72].map(|x| {
            let [r, g, b, _] = picture.pixels[(16 * SIZE[0] + x) as usize];
            [r, g, b]
        });
        assert_eq!(colors, [RED, BLUE, GREEN, GREEN, BLUE, GREEN]);
        assert_eq!(picture.pixels[0][..3], BLACK);
    }
}

/// A square from many triangles, whose left half is one part and whose right half another.
fn two_halves() -> String {
    const SIDE: u32 = 32;
    let mut data = Vec::new();
    for y in 0..=SIDE {
        for x in 0..=SIDE {
            let at = |i: u32| (i as f32 / SIDE as f32 - 0.5) * 1.8;
            for value in [at(x), at(y), 0.0] {
                data.extend(value.to_le_bytes());
            }
        }
    }
    let corners = (SIDE + 1) * (SIDE + 1);
    let places = data.len();
    for half in [0..SIDE / 2, SIDE / 2..SIDE] {
        for y in 0..SIDE {
            for x in half.clone() {
                let a = y * (SIDE + 1) + x;
                let b = a + SIDE + 1;
                for i in [a, a + 1, b, a + 1, b + 1, b] {
                    data.extend(i.to_le_bytes());
                }
            }
        }
    }
    let half = SIDE * SIDE / 2 * 6;
    let part = |i: u32| {
        format!(
            r#"{{"attributes":{{"POSITION":0}},"indices":{},"material":{i}}}"#,
            i + 1
        )
    };
    format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],
        "nodes":[{{"mesh":0}}],"materials":[{{}},{{"doubleSided":true}}],
        "meshes":[{{"primitives":[{},{}]}}],
        "accessors":[
          {{"bufferView":0,"componentType":5126,"count":{corners},"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]}},
          {{"bufferView":1,"componentType":5125,"count":{half},"type":"SCALAR"}},
          {{"bufferView":1,"byteOffset":{},"componentType":5125,"count":{half},"type":"SCALAR"}}],
        "bufferViews":[
          {{"buffer":0,"byteOffset":0,"byteLength":{places}}},
          {{"buffer":0,"byteOffset":{places},"byteLength":{}}}],
        "buffers":[{{"byteLength":{},"uri":"data:application/octet-stream;base64,{}"}}]}}"#,
        part(0),
        part(1),
        half * 4,
        half * 8,
        data.len(),
        base64(&data)
    )
}

fn base64(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::new();
    for three in data.chunks(3) {
        let byte = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let all = byte(0) << 16 | byte(1) << 8 | byte(2);
        for i in 0..4 {
            let sign = SIGNS[(all >> (18 - i * 6) & 63) as usize] as char;
            text.push(if i <= three.len() { sign } else { '=' });
        }
    }
    text
}
