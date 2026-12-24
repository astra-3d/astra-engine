//! See-through surfaces: whatever is in front of what, and in whatever order they are drawn.

use ae_app::App;
use ae_render::{
    Camera, Gpu, Kind, Look, Material, MaterialId, Mesh, MeshInstance, Picture, Scene, SceneGem,
    Sun, Tone, WaitsForKinds,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

const SIZE: [u32; 2] = [64, 64];

/// Takes the share of its fourth word away, and sends its first three as light.
const PANE: &str = "fn surface(at: Pixel) -> Surface {
    var out: Surface;
    out.light = own_color(at.material, 0u) * own_number(at.material, 3u);
    out.normal = at.normal;
    out.roughness = 1.0;
    out.opacity = own_number(at.material, 3u);
    return out;
}";

fn kind(wgsl: &str) -> Kind {
    Kind {
        name: "pane".into(),
        wgsl: wgsl.into(),
        see_through: true,
        ..Kind::default()
    }
}

/// Without any light, except what surfaces send themselves.
fn app(gpu: &Gpu, make: impl FnOnce(&mut Scene) -> Vec<(MaterialId, Vec3, Vec3)>) -> App {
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
        ambient: [0.0; 3],
        ..Sun::default()
    });
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let things = make(&mut scene).into_iter().map(|(material, place, size)| {
        let mesh = scene.add_mesh(&Mesh::cuboid(size, material)).unwrap();
        (MeshInstance(mesh), Transform::at(place))
    });
    let things: Vec<_> = things.collect();
    let world = app.world_mut();
    world.spawn_batch(things);
    world.spawn((Camera::default(), Transform::IDENTITY));
    app
}

fn pane(scene: &mut Scene, wgsl: &str, words: [f32; 4]) -> MaterialId {
    let kind = scene.add_kind(kind(wgsl)).unwrap();
    let material = scene.add_material(Material {
        kind,
        ..Material::default()
    });
    scene.set_words(material, &words.map(f32::to_bits));
    material
}

fn linear(byte: u8) -> f32 {
    let value = f32::from(byte) / 255.0;
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

fn at(picture: &Picture, x: u32) -> [f32; 3] {
    let [r, g, b, _] = picture.pixels[(32 * SIZE[0] + x) as usize];
    [r, g, b].map(linear)
}

const FLAT: Vec3 = Vec3::new(6.0, 6.0, 0.02);

/// Panes from far to near, one over the other, as they are to look.
fn over(panes: &[[f32; 4]]) -> [f32; 3] {
    panes.iter().fold([0.0; 3], |behind, [r, g, b, a]| {
        let mut own = [r, g, b].into_iter();
        behind.map(|behind| behind * (1.0 - a) + own.next().unwrap() * a)
    })
}

/// The front of a pane is the only side that is drawn, so each is one surface.
#[test]
fn panes_look_the_same_in_every_order() {
    let Some(gpu) = Gpu::for_test() else { return };
    let red = [1.0, 0.0, 0.0, 0.6];
    let green = [0.0, 1.0, 0.0, 0.5];
    let blue = [0.0, 0.0, 1.0, 0.7];
    let all: [(&[[f32; 4]], &[f32]); 4] = [
        (&[red], &[-5.0]),
        (&[red, green], &[-5.0, -4.9]),
        (&[red, green], &[-900.0, -4.0]),
        (&[blue, red, green], &[-8.0, -4.8, -3.5]),
    ];
    for (panes, places) in all {
        let wanted = over(panes);
        for turn in 0..panes.len() {
            let mut app = app(&gpu, |scene| {
                let count = panes.len();
                let order = (0..count).map(|i| (i + turn) % count);
                order
                    .map(|i| {
                        let place = Vec3::new(0.0, 0.0, places[i]);
                        let size = FLAT * Vec3::new(1.0, 1.0, 1.0).with_x(places[i].abs());
                        let size = size.with_y(places[i].abs() * 2.0);
                        (pane(scene, PANE, panes[i]), place, size)
                    })
                    .collect()
            });
            let seen = at(&Picture::take(&mut app, SIZE), 32);
            for (seen, wanted) in seen.into_iter().zip(wanted) {
                // The little that every surface mirrors is dark here, and takes a bit away.
                let is_near = (seen - wanted).abs() < 0.03;
                assert!(
                    is_near,
                    "{seen} and not {wanted}: {places:?}, turned {turn}"
                );
            }
        }
    }
}

#[test]
fn solid_things_hide_them_and_are_seen_through_them() {
    let Some(gpu) = Gpu::for_test() else { return };
    let glass = "fn surface(at: Pixel) -> Surface {
        var out: Surface;
        out.normal = at.normal;
        out.roughness = 1.0;
        out.opacity = 1.0;
        // Only red goes through, and what is less than 3 m behind it shines green.
        out.through = vec3f(1.0, 0.0, 0.0);
        out.light = vec3f(0.0, f32(gap(at) < 3.0), 0.0);
        return out;
    }";
    let lamp = "fn surface(at: Pixel) -> Surface {
        var out: Surface;
        out.normal = at.normal;
        out.light = vec3f(0.5);
        return out;
    }";
    let mut app = app(&gpu, |scene| {
        let glass = pane(scene, glass, [0.0; 4]);
        let solid = scene
            .add_kind(Kind {
                name: "lamp".into(),
                wgsl: lamp.into(),
                ..Kind::default()
            })
            .unwrap();
        let solid = scene.add_material(Material {
            kind: solid,
            ..Material::default()
        });
        let cube = Vec3::splat(1.0);
        vec![
            (glass, Vec3::new(0.0, 0.0, -4.0), FLAT),
            (solid, Vec3::new(-1.6, 0.0, -9.0), cube * 2.0),
            (solid, Vec3::new(0.6, 0.0, -5.0), cube),
            (solid, Vec3::new(1.0, 0.0, -2.0), cube * 0.5),
        ]
    });
    let picture = Picture::take(&mut app, SIZE);
    let near = |x, wanted: [f32; 3]| {
        let seen = at(&picture, x);
        let is_near = seen
            .into_iter()
            .zip(wanted)
            .all(|(a, b)| (a - b).abs() < 0.03);
        assert!(is_near, "{seen:?} and not {wanted:?} at {x}");
    };
    // Far behind it, close behind it, and in front of it.
    near(22, [0.48, 0.0, 0.0]);
    near(38, [0.48, 1.0, 0.0]);
    near(62, [0.5, 0.5, 0.5]);
}

/// What is behind it is seen elsewhere, and blurred where it says so.
#[test]
fn glass_bends_and_blurs() {
    let Some(gpu) = Gpu::for_test() else { return };
    let seen = |rest: &str| {
        let glass = format!(
            "fn surface(at: Pixel) -> Surface {{
                var out: Surface;
                out.normal = normalize(at.normal + vec3f(0.5, 0.0, 0.0));
                out.roughness = 1.0;
                out.opacity = 1.0;
                out.through = vec3f(1.0);
                {rest}
                return out;
            }}"
        );
        let mut app = app(&gpu, |scene| {
            let lamp = "fn surface(at: Pixel) -> Surface {
                var out: Surface;
                out.normal = at.normal;
                out.light = vec3f(1.0);
                return out;
            }";
            let glass = pane(scene, &glass, [0.0; 4]);
            let kind = scene
                .add_kind(Kind {
                    name: "lamp".into(),
                    wgsl: lamp.into(),
                    ..Kind::default()
                })
                .unwrap();
            let lamp = scene.add_material(Material {
                kind,
                ..Material::default()
            });
            vec![
                (glass, Vec3::new(0.0, 0.0, -4.0), FLAT),
                (lamp, Vec3::new(0.0, 0.0, -8.0), Vec3::new(1.5, 20.0, 0.1)),
            ]
        });
        let picture = Picture::take(&mut app, SIZE);
        let row: Vec<f32> = (0..SIZE[0]).map(|x| at(&picture, x)[0]).collect();
        let sum: f32 = row.iter().sum();
        let middle = (0..).zip(&row).map(|(x, v)| x as f32 * v).sum::<f32>() / sum;
        let most = row.iter().fold(0.0_f32, |a, b| a.max(*b));
        (middle, most)
    };
    let (straight, bright) = seen("");
    assert!(
        (straight - 31.5).abs() < 0.3 && bright > 0.9,
        "{straight} {bright}"
    );
    let (bent, _) = seen("out.bend = 0.5; out.thick = 1.0;");
    assert!((bent - straight).abs() > 1.5, "{bent} {straight}");
    let (_, blurred) = seen("out.blur = 0.6;");
    assert!(blurred < 0.8 && blurred > 0.1, "{blurred}");
}
