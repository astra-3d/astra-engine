//! What surfaces have besides colour, roughness and metal, and what lies on others.

use ae_app::App;
use ae_render::{
    Camera, Edges, Extras, Gpu, Kind, Look, Material, MaterialId, Mesh, MeshInstance, Picture,
    Scene, SceneGem, Sun, Tone, WaitsForKinds,
};
use ae_world::Transform;
use ae_world::glam::Vec3;

const SIZE: [u32; 2] = [160, 120];

fn app(gpu: &Gpu, sun: Sun, eye: Transform) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem);
    Picture::set_up(&mut app, gpu);
    app.insert_resource(WaitsForKinds);
    app.insert_resource(Look {
        tone: Tone::Plain,
        edges: Edges::Off,
        ..Look::default()
    });
    app.insert_resource(sun);
    app.world_mut().spawn((Camera::default(), eye));
    app
}

fn surface(lines: &str) -> String {
    format!(
        "fn surface(at: Pixel) -> Surface {{
            var out: Surface;
            out.normal = at.normal;
            out.roughness = 1.0;
            {lines}
            return out;
        }}"
    )
}

fn material(app: &mut App, kind: Kind) -> MaterialId {
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let kind = scene.add_kind(kind).unwrap();
    scene.add_material(Material {
        kind,
        ..Material::default()
    })
}

fn add(app: &mut App, material: MaterialId, size: Vec3, place: Transform) {
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let mesh = MeshInstance(scene.add_mesh(&Mesh::cuboid(size, material)).unwrap());
    app.world_mut().spawn((mesh, place));
}

fn kind(lines: &str, extras: Extras) -> Kind {
    Kind {
        name: "test".into(),
        wgsl: surface(lines).into(),
        extras,
        ..Kind::default()
    }
}

/// A plate that looks at the camera, with the sun from a direction. The colour in its middle.
fn plate(gpu: &Gpu, sun: Vec3, lines: &str, extras: Extras) -> [u8; 3] {
    let light = Sun {
        direction: sun,
        color: [1.0; 3],
        ambient: [0.0; 3],
    };
    let mut app = app(gpu, light, Transform::at(Vec3::Z * 3.0));
    let material = material(&mut app, kind(lines, extras));
    // Thin, or its front would shade its back.
    let size = Vec3::new(4.0, 4.0, 0.001);
    add(&mut app, material, size, Transform::IDENTITY);
    let [r, g, b, _] = Picture::take(&mut app, SIZE).at(80, 60);
    [r, g, b]
}

const NONE: Extras = Extras {
    coat: false,
    fuzz: false,
    stretch: false,
    inside: false,
    mirrors: false,
};

#[test]
fn varnish_shines_on_dull_things() {
    let Some(gpu) = Gpu::for_test() else { return };
    let lines = "out.color = vec3f(0.1, 0.0, 0.0);
        out.coat = 1.0; out.coat_roughness = 0.2; out.coat_normal = at.normal;";
    let coat = Extras { coat: true, ..NONE };
    let [dull, shiny] = [NONE, coat].map(|extras| plate(&gpu, Vec3::Z, lines, extras));
    assert!(dull[1] < 40, "{dull:?}");
    assert!(shiny[1] > 200, "{shiny:?}");
    // From the side, the sun is not mirrored to the eye, and the colour stays.
    let side = Vec3::new(1.0, 0.0, 1.0);
    let [dull, shiny] = [NONE, coat].map(|extras| plate(&gpu, side, lines, extras));
    assert!(shiny[0].abs_diff(dull[0]) < 12, "{shiny:?} {dull:?}");
}

#[test]
fn light_inside_comes_out_in_the_shadow() {
    let Some(gpu) = Gpu::for_test() else { return };
    let inside = Extras {
        inside: true,
        ..NONE
    };
    let skin = "out.color = vec3f(0.8); out.inside = vec3f(1.0, 0.2, 0.0);";
    // A little behind the edge of the shadow.
    let grazing = Vec3::new(1.0, 0.0, -0.15);
    assert_eq!(plate(&gpu, grazing, skin, NONE), [0; 3]);
    let [r, g, b] = plate(&gpu, grazing, skin, inside);
    assert!(r > 40 && r > g + 20 && b == 0, "{r} {g} {b}");
    // Skin is thick, and a leaf is not.
    assert_eq!(plate(&gpu, Vec3::NEG_Z, skin, inside), [0; 3]);
    let leaf = format!("{skin} out.thin = 1.0;");
    let [r, g, _] = plate(&gpu, Vec3::NEG_Z, &leaf, inside);
    assert!(r > 200 && g < r - 60, "{r} {g}");
}

#[test]
fn scratches_stretch_the_shine_across_them() {
    let Some(gpu) = Gpu::for_test() else { return };
    let stretch = Extras {
        stretch: true,
        ..NONE
    };
    let metal = |along: &str| {
        format!(
            "out.color = vec3f(0.9); out.metallic = 1.0; out.roughness = 0.4;
             out.stretch = 0.9; out.scratches = {along};"
        )
    };
    let side = Vec3::new(0.6, 0.0, 1.0);
    let across = plate(&gpu, side, &metal("vec3f(0.0, 1.0, 0.0)"), stretch);
    let along = plate(&gpu, side, &metal("vec3f(1.0, 0.0, 0.0)"), stretch);
    assert!(across[0] > along[0] + 40, "{across:?} {along:?}");
}

#[test]
fn fuzz_is_bright_at_the_edge_of_light() {
    let Some(gpu) = Gpu::for_test() else { return };
    let fuzz = Extras { fuzz: true, ..NONE };
    let lines =
        "out.color = vec3f(0.02); out.fuzz = vec3f(0.0, 0.0, 1.0); out.fuzz_roughness = 0.4;";
    let side = Vec3::new(1.0, 0.0, 0.2);
    let [without, with] = [NONE, fuzz].map(|extras| plate(&gpu, side, lines, extras));
    assert!(with[2] > without[2] + 10, "{with:?} {without:?}");
    let ahead = plate(&gpu, Vec3::Z, lines, fuzz);
    // Only the fibres are blue, and they add nothing where the light comes from the front.
    let blue = |[r, _, b]: [u8; 3]| b - r;
    assert!(blue(ahead) < blue(with), "{ahead:?} {with:?}");
}

/// Something that glows stands behind a smooth floor. The floor shows it where a mirror would.
#[test]
fn a_smooth_floor_mirrors_what_stands_on_it() {
    let Some(gpu) = Gpu::for_test() else { return };
    let seen = |mirrors| {
        let dark = Sun {
            color: [0.0; 3],
            ambient: [0.0; 3],
            ..Sun::default()
        };
        let eye = Transform::at(Vec3::new(0.0, 1.0, 4.0)).looking_at(Vec3::new(0.0, 0.5, 0.0));
        let mut app = app(&gpu, dark, eye);
        let floor = kind(
            "out.color = vec3f(1.0); out.metallic = 1.0; out.roughness = 0.05;",
            Extras { mirrors, ..NONE },
        );
        let floor = material(&mut app, floor);
        let place = Transform::at(Vec3::Y * -0.05);
        add(&mut app, floor, Vec3::new(20.0, 0.1, 20.0), place);
        let glow = material(&mut app, kind("out.light = vec3f(0.0, 0.5, 0.0);", NONE));
        let place = Transform::at(Vec3::new(0.0, 0.5, -0.5));
        add(&mut app, glow, Vec3::ONE, place);
        let picture = Picture::take(&mut app, SIZE);
        if let Ok(folder) = std::env::var("AE_PICTURES") {
            let file = format!("{folder}/floor-{mirrors}.png");
            picture.save(file).unwrap();
        }
        // On the box, on the floor right before it, and beside that.
        [(80, 58), (80, 85), (20, 85)].map(|(x, y)| picture.at(x, y)[1])
    };
    let [thing, before, beside] = seen(true);
    assert!(thing > 100, "{thing}");
    assert!(before.abs_diff(thing) < 16, "{before} {thing}");
    assert!(beside < 10, "{beside}");
    let [_, before, _] = seen(false);
    assert!(before < 10, "{before}");
}

/// Its box paints what is in it, and nothing else, also when the camera is in the box.
#[test]
fn a_sticker_lies_on_what_is_in_its_box() {
    let Some(gpu) = Gpu::for_test() else { return };
    let light = Sun {
        color: [0.0; 3],
        ambient: [1.0; 3],
        ..Sun::default()
    };
    let eye = Vec3::new(0.0, 4.0, 0.01);
    for high in [1.0, 20.0] {
        let mut app = app(&gpu, light, Transform::at(eye).looking_at(Vec3::ZERO));
        let gray = material(&mut app, kind("out.color = vec3f(0.2);", NONE));
        let place = Transform::at(Vec3::Y * -0.5);
        add(&mut app, gray, Vec3::new(20.0, 1.0, 20.0), place);
        let red = Kind {
            decal: true,
            ..kind(
                "out.color = vec3f(1.0, 0.0, 0.0); out.opacity = step(0.5, at.uv.x);",
                NONE,
            )
        };
        let red = material(&mut app, red);
        add(
            &mut app,
            red,
            Vec3::new(2.0, high, 2.0),
            Transform::IDENTITY,
        );
        let picture = Picture::take(&mut app, SIZE);
        // In the box where it covers, where it is clear, and outside.
        let [on, clear, beside] = [90, 70, 130].map(|x| picture.at(x, 60));
        assert_eq!(on, [255, 0, 0, 255], "{high}");
        assert_eq!(clear, beside, "{high}");
        assert!(beside[0] < 140 && beside[0] == beside[1], "{beside:?}");
    }
}

/// A lens spreads the light of a bright thing over what is beside it.
#[test]
fn bright_things_glow_only_if_asked() {
    let Some(gpu) = Gpu::for_test() else { return };
    let seen = |glow| {
        let dark = Sun {
            color: [0.0; 3],
            ambient: [0.0; 3],
            ..Sun::default()
        };
        let mut app = app(&gpu, dark, Transform::at(Vec3::Z * 5.0));
        app.insert_resource(Look {
            edges: Edges::Off,
            glow,
            ..Look::default()
        });
        let black = material(&mut app, kind("", NONE));
        let behind = Transform::at(Vec3::Z * -1.0);
        add(&mut app, black, Vec3::new(40.0, 40.0, 0.1), behind);
        let lamp = material(&mut app, kind("out.light = vec3f(8.0, 4.0, 1.0);", NONE));
        add(&mut app, lamp, Vec3::splat(0.5), Transform::IDENTITY);
        let picture = Picture::take(&mut app, SIZE);
        if let Ok(folder) = std::env::var("AE_PICTURES") {
            picture.save(format!("{folder}/glow-{glow}.png")).unwrap();
        }
        [80, 98, 140].map(|x| u32::from(picture.at(x, 60)[0]))
    };
    let [_, near, far] = seen(0.0);
    assert!(near <= 1 && far <= 1, "{near} {far}");
    let [on, near, far] = seen(0.2);
    assert!(on > 200 && near > far + 10 && far > 2, "{on} {near} {far}");
}

#[test]
fn scratches_without_a_direction_are_like_none() {
    let Some(gpu) = Gpu::for_test() else { return };
    let stretch = Extras {
        stretch: true,
        ..NONE
    };
    let lines = "out.color = vec3f(0.5); out.metallic = 1.0; out.roughness = 0.5;
        out.stretch = 0.9; out.scratches = at.normal;";
    let side = Vec3::new(1.0, 0.0, 1.0);
    let [without, with] = [NONE, stretch].map(|extras| plate(&gpu, side, lines, extras));
    assert!(with[0].abs_diff(without[0]) < 3, "{with:?} {without:?}");
}
