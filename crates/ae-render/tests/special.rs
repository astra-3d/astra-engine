//! Materials that do more than colour: bent normals, holes, both sides, and corners that move.

use ae_app::App;
use ae_render::{
    Camera, Detail, Gpu, Image, ImageKind, Kind, Look, Material, MaterialId, Mesh, MeshId,
    MeshInstance, Model, Picture, Primitive, Scene, SceneGem, Sun, Tone, Vertex, WaitsForKinds,
};
use ae_world::Transform;
use ae_world::glam::{Quat, Vec3};

const SIZE: [u32; 2] = [96, 32];
const LIGHT: &str = "var out: Surface;
    out.normal = at.normal;
    out.roughness = 1.0;";

/// Three things beside each other, only in the light from all sides unless there is a sun.
fn app(gpu: &Gpu, sun: Vec3, make: impl FnOnce(&mut Scene) -> [(MeshId, Quat); 3]) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(WaitsForKinds);
    app.insert_resource(Look {
        tone: Tone::Plain,
        ..Look::default()
    });
    app.insert_resource(Sun {
        direction: sun,
        color: [f32::from(sun != Vec3::ZERO); 3],
        ambient: [f32::from(sun == Vec3::ZERO); 3],
    });
    let things = make(&mut app.world_mut().resource_mut::<Scene>());
    let world = app.world_mut();
    for ((mesh, turn), x) in things.into_iter().zip([-1.0, 0.0, 1.0]) {
        let place = Transform {
            rotation: turn,
            ..Transform::at(Vec3::new(x * 2.0, 0.0, -4.0))
        };
        world.spawn((MeshInstance(mesh), place));
    }
    world.spawn((Camera::default(), Transform::IDENTITY));
    app
}

fn seen(app: &mut App) -> [[u8; 3]; 3] {
    let picture = Picture::take(app, SIZE);
    [25, 48, 71].map(|x| {
        let [r, g, b, _] = picture.pixels[(16 * SIZE[0] + x) as usize];
        [r, g, b]
    })
}

/// A square that looks along z, with u to the right and v down.
fn square(material: MaterialId) -> Mesh {
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y, 0.0],
        normal: [0.0, 0.0, 1.0],
        uv: [x + 0.5, 0.5 - y],
    };
    Mesh {
        vertices: vec![
            corner(-0.75, -0.75),
            corner(0.75, -0.75),
            corner(0.75, 0.75),
            corner(-0.75, 0.75),
        ],
        primitives: vec![Primitive {
            indices: vec![0, 1, 2, 0, 2, 3],
            material,
        }],
    }
}

/// The same with cells.
fn regolith(scene: &mut Scene, material: MaterialId) -> MeshId {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("square.gltf");
    let mut data = Vec::new();
    for (x, y) in [
        (-0.75_f32, -0.75_f32),
        (0.75, -0.75),
        (0.75, 0.75),
        (-0.75, 0.75),
    ] {
        for value in [x, y, 0.0] {
            data.extend(value.to_le_bytes());
        }
    }
    for index in [0_u32, 1, 2, 0, 2, 3] {
        data.extend(index.to_le_bytes());
    }
    std::fs::write(folder.path().join("data.bin"), data).unwrap();
    let text = r#"{"asset":{"version":"2.0"},"scene":0,"scenes":[{"nodes":[0]}],
        "nodes":[{"mesh":0}],"materials":[{}],
        "meshes":[{"primitives":[{"attributes":{"POSITION":0},"indices":1,"material":0}]}],
        "accessors":[
          {"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-1,-1,0],"max":[1,1,0]},
          {"bufferView":1,"componentType":5125,"count":6,"type":"SCALAR"}],
        "bufferViews":[
          {"buffer":0,"byteOffset":0,"byteLength":48},
          {"buffer":0,"byteOffset":48,"byteLength":24}],
        "buffers":[{"byteLength":72,"uri":"data.bin"}]}"#;
    std::fs::write(&path, text).unwrap();
    let model = Model::read(&path).unwrap().with_detail(Detail::Regolith);
    let mesh = scene.add_model(model).unwrap();
    scene.dress(mesh, &[material])
}

fn material(scene: &mut Scene, kind: Kind) -> MaterialId {
    let kind = scene.add_kind(kind).unwrap();
    scene.add_material(Material {
        kind,
        ..Material::default()
    })
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLACK: [u8; 3] = [0, 0, 0];

#[test]
fn a_texture_bends_the_surface() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Bent to the right, and up.
    for (texel, bright) in [
        ([230, 128, 200, 255], Vec3::X),
        ([128, 230, 200, 255], Vec3::Y),
    ] {
        for (way, is_bright) in [(bright, true), (-bright, false)] {
            let sun = (way + Vec3::Z * 0.3).normalize();
            let mut app = app(&gpu, sun, |scene| {
                let bumps = scene.add_texture(Image {
                    size: [1, 1],
                    pixels: vec![texel],
                    kind: ImageKind::Data,
                });
                let bent = scene.add_material(Material {
                    normal_texture: bumps.ok(),
                    ..Material::default()
                });
                let flat = scene.add_material(Material::default());
                let [bent, flat] = [bent, flat].map(|m| scene.add_mesh(&square(m)).unwrap());
                // Upside down, the texture is too, but turned round the eye it is not seen so.
                let turn = Quat::from_rotation_z(std::f32::consts::PI);
                [(bent, Quat::IDENTITY), (flat, Quat::IDENTITY), (bent, turn)]
            });
            let [bent, flat, turned] = seen(&mut app).map(|c| c[0]);
            assert_eq!(bent > flat, is_bright, "{bent} {flat}, sun {sun}");
            assert_eq!(turned < flat, is_bright, "{turned} {flat}, sun {sun}");
        }
    }
}

#[test]
fn holes_and_both_sides_are_seen() {
    let Some(gpu) = Gpu::for_test() else { return };
    for has_cells in [false, true] {
        let mut app = app(&gpu, Vec3::ZERO, |scene| {
            // Red in front and green behind.
            let both = format!(
                "fn surface(at: Pixel) -> Surface {{ {LIGHT}
                let is_back = to_own(at.thing, at.normal).z < 0.0;
                out.light = select(vec3f(1.0, 0.0, 0.0), vec3f(0.0, 1.0, 0.0), is_back);
                out.opacity = 1.0;
                return out; }}"
            );
            let hole = both.replace(
                "out.opacity = 1.0",
                "out.opacity = f32(abs(at.own.x) > 0.5)",
            );
            let both = Kind {
                name: "both".into(),
                wgsl: both.into(),
                both_sides: true,
                ..Kind::default()
            };
            let hole = Kind {
                name: "hole".into(),
                wgsl: hole.into(),
                holes: true,
                ..Kind::default()
            };
            let mut mesh = |kind| {
                let material = material(scene, kind);
                if has_cells {
                    regolith(scene, material)
                } else {
                    scene.add_mesh(&square(material)).unwrap()
                }
            };
            let (both, hole) = (mesh(both), mesh(hole));
            let turn = Quat::from_rotation_y(std::f32::consts::PI);
            [(both, Quat::IDENTITY), (hole, Quat::IDENTITY), (both, turn)]
        });
        assert_eq!(seen(&mut app), [RED, BLACK, GREEN], "cells: {has_cells}");
        // Beside the hole it is there.
        let picture = Picture::take(&mut app, SIZE);
        assert_eq!(picture.pixels[16 * 96 + 41][..3], RED);
    }
}

#[test]
fn corners_move_and_are_not_lost() {
    let Some(gpu) = Gpu::for_test() else { return };
    for has_cells in [false, true] {
        let mut app = app(&gpu, Vec3::ZERO, |scene| {
            // Far below the picture at first. What is moved further than told is held back.
            let wgsl = |up: f32| {
                format!(
                    "fn surface(at: Pixel) -> Surface {{ {LIGHT}
                    out.light = vec3f(1.0, 0.0, 0.0);
                    return out; }}
                    fn moved(at: Pixel) -> vec3f {{ return vec3f(0.0, {up:?}, 0.0); }}"
                )
            };
            let mut mesh = |up, reach| {
                let kind = Kind {
                    name: "moved".into(),
                    wgsl: wgsl(up).into(),
                    reach,
                    ..Kind::default()
                };
                let material = material(scene, kind);
                if has_cells {
                    regolith(scene, material)
                } else {
                    scene.add_mesh(&square(material)).unwrap()
                }
            };
            [(20.0, 25.0), (20.0, 2.0), (0.0, 1.0)]
                .map(|(up, reach)| (mesh(up, reach), Quat::IDENTITY))
        });
        let world = app.world_mut();
        let mut all = world.query::<(&MeshInstance, &mut Transform)>();
        for (i, (_, mut place)) in all.iter_mut(world).enumerate() {
            if i < 2 {
                place.translation.y = -20.0;
            }
        }
        assert_eq!(seen(&mut app), [RED, BLACK, RED], "cells: {has_cells}");
    }
}

/// The surface of a wave is lit as if it had been a wave from the start.
#[test]
fn what_moves_is_lit_as_it_is_turned() {
    let Some(gpu) = Gpu::for_test() else { return };
    let mut app = app(&gpu, Vec3::X, |scene| {
        let wgsl = |slope: f32| {
            format!(
                "fn surface(at: Pixel) -> Surface {{ {LIGHT}
                out.color = vec3f(0.5);
                return out; }}
                fn moved(at: Pixel) -> vec3f {{ return vec3f(0.0, 0.0, at.own.x * {slope:?}); }}"
            )
        };
        [-1.0, 0.0, 1.0].map(|slope| {
            let kind = Kind {
                name: "wave".into(),
                wgsl: wgsl(slope).into(),
                reach: 2.0,
                ..Kind::default()
            };
            let material = material(scene, kind);
            let mesh = scene.add_mesh(&square(material)).unwrap();
            (mesh, Quat::IDENTITY)
        })
    });
    let [right, flat, left] = seen(&mut app).map(|c| c[0]);
    assert!(right > 100 && flat < 5 && left < 5, "{right} {flat} {left}");
}
