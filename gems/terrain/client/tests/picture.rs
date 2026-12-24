//! Pictures of land.

use std::io::Result;
use std::path::Path;

use ae_gem_terrain_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Kind, Material, Picture, SceneGem, WaitsForKinds};

struct Hills;

/// Small hills with snow on one side, as far pages show them only roughly.
struct Snow;

impl Ground for Snow {
    fn height(&self, x: f64, z: f64) -> f32 {
        Hills.height(x, z) + ((x / 9.0).sin() * (z / 11.0).sin() * 5.0) as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let snow = f32::from(u8::from((x / 13.0).sin() * (z / 9.0).sin() > 0.3));
        [1.0 - snow, 0.0, 0.0, snow, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Snow {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

/// A straight ridge that crosses the grid at an angle.
struct Ridge;

impl Ground for Ridge {
    fn height(&self, x: f64, z: f64) -> f32 {
        // Counted from the corner of the land.
        let (x, z) = (x - 2_560.0, z - 2_560.0);
        (200.0 - (x * 0.34 + z * 0.94 + 200.0).abs() * 0.4) as f32
    }

    fn layers(&self, _: f64, _: f64) -> [f32; 8] {
        [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Ridge {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

impl Ground for Hills {
    fn height(&self, x: f64, z: f64) -> f32 {
        let wave = |v: f64, length: f64| (v / length).sin();
        (wave(x, 430.0) * wave(z, 510.0) * 220.0 + wave(x + z, 47.0) * 6.0 + 150.0) as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let rock = ((self.height(x, z) - 200.0) / 60.0).clamp(0.0, 1.0);
        [1.0 - rock, rock, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Hills {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

fn cook_at(folder: &Path, middle: Sector) -> Land {
    cook_from(&Hills, folder, middle)
}

fn cook_from(source: &impl Source, folder: &Path, middle: Sector) -> Land {
    let area = Area {
        first: Sector::new(middle.x - 2, middle.z - 2),
        size: [5, 5],
    };
    cook(source, area, Scale::for_range(-100.0, 400.0), folder).unwrap()
}

fn app(gpu: &Gpu, land: Land, middle: Sector, from: Vec3, to: Vec3) -> App {
    let mut app = App::new();
    app.add_gem(SceneGem).add_gem(TerrainGem::new(land));
    Picture::set_up(&mut app, gpu);
    let place = Transform::at(from).looking_at(to);
    app.world_mut().spawn((middle, place, Camera::default()));
    app
}

const SIZE: [u32; 2] = [800, 450];

/// The picture once everything is loaded.
fn settled(app: &mut App) -> Picture {
    for _ in 0..2_000 {
        let picture = Picture::take(app, SIZE);
        if app.world().resource::<Terrain>().is_settled() {
            return picture;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("the land does not load");
}

/// Pixels in which nothing was drawn.
fn holes(picture: &Picture) -> usize {
    picture.pixels.iter().filter(|p| p[3] == 0).count()
}

#[test]
fn land_is_the_same_a_million_kilometres_away() {
    let Some(gpu) = Gpu::for_test() else { return };
    // Coarse pages start at every 32nd sector, so both places have to be alike in that.
    let mut pictures = [Sector::ORIGIN, Sector::new(976_576, -976_576)].map(|middle| {
        let folder = tempfile::tempdir().unwrap();
        let land = cook_at(folder.path(), middle);
        let from = Vec3::new(300.0, 520.0, 500.0);
        let mut app = app(&gpu, land, middle, from, Vec3::new(-100.0, 100.0, -400.0));
        settled(&mut app)
    });
    if let Ok(path) = std::env::var("AE_TEST_PICTURE") {
        pictures[0].save(path).unwrap();
    }
    let there = pictures[1].pixels.split_off(0);
    let different = pictures[0]
        .pixels
        .iter()
        .zip(&there)
        .filter(|(a, b)| a != b);
    assert_eq!(different.count(), 0);
    assert!(holes(&pictures[0]) < there.len() / 3);
}

#[test]
fn there_are_no_holes_from_the_first_page_on() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    let from = Vec3::new(-300.0, 900.0, 200.0);
    // So steep that there is no sky in the picture.
    let mut app = app(
        &gpu,
        land,
        Sector::ORIGIN,
        from,
        Vec3::new(-250.0, 0.0, -100.0),
    );
    let (mut full, mut steps) = (false, 0);
    for _ in 0..2_000 {
        let holes = holes(&Picture::take(&mut app, SIZE));
        assert!(
            !full || holes == 0,
            "{holes} holes after {steps} frames with land"
        );
        full |= holes == 0;
        steps += u32::from(full);
        if app.world().resource::<Terrain>().is_settled() {
            assert!(steps > 3, "{steps}");
            return;
        }
    }
    panic!("the land does not load");
}

#[test]
fn nothing_jumps_when_pages_change_places() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_from(&Snow, folder.path(), Sector::ORIGIN);
    let from = Vec3::new(-900.0, 420.0, 900.0);
    let to = from + Vec3::new(1.0, -0.2, -1.0);
    let mut app = app(&gpu, land, Sector::ORIGIN, from, to);
    let mut last = settled(&mut app);
    let (mut worst, mut usual) = (0.0_f32, Vec::new());
    for i in 1..300 {
        let world = app.world_mut();
        let mut cameras = world.query_filtered::<&mut Transform, With<Camera>>();
        let step = Vec3::new(0.7, 0.0, -0.7) * 0.1 * i as f32;
        cameras.single_mut(world).unwrap().translation = from + step;
        let next = settled(&mut app);
        // The largest change in a tile of 25 pixels.
        for tile in 0..32 * 18 {
            let [x, y] = [tile % 32, tile / 32].map(|n| n * 25);
            let sum: u32 = (0..625)
                .map(|n| [x + n % 25, y + n / 25])
                .map(|[x, y]| u32::from(last.at(x, y)[1].abs_diff(next.at(x, y)[1])))
                .sum();
            let change = sum as f32 / 625.0;
            worst = worst.max(change);
            usual.push(change);
        }
        last = next;
    }
    usual.sort_by(f32::total_cmp);
    let usual = usual[usual.len() * 99 / 100];
    println!("jumps: {worst}, usual {usual}");
    assert!(worst < 3.0, "{worst}");
}

#[test]
fn light_from_behind_a_ridge_stays_there() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_from(&Ridge, folder.path(), Sector::ORIGIN);
    let (from, to) = (Vec3::new(0.0, 100.0, 150.0), Vec3::new(0.0, 200.0, -200.0));
    let mut app = app(&gpu, land, Sector::ORIGIN, from, to);
    // Low behind the ridge, so that the whole side that one sees lies in the dark.
    let mut sun = app.world_mut().resource_mut::<Sun>();
    sun.direction = Vec3::new(-0.34, 0.2, -0.94).normalize();
    sun.ambient = [0.0; 3];
    let picture = settled(&mut app);
    let land = picture.pixels.iter().filter(|p| p[3] > 0);
    let bright = land.clone().filter(|p| p[1] > 40).count();
    println!("ridge: {bright} of {}", land.count());
    assert!(bright < 5, "{bright}");
}

#[test]
fn a_damaged_page_leaves_the_coarser_one() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    std::fs::write(folder.path().join("2_0_0.land"), "damaged").unwrap();
    let mut app = app(&gpu, land, Sector::ORIGIN, Vec3::Y * 700.0, Vec3::NEG_Z);
    assert_eq!(holes(&settled(&mut app)), 0);
}

#[test]
fn boxes_stand_on_the_ground_that_queries_give() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    let ground = Hills.height(40.0 + 2560.0, 2560.0 - 60.0);
    let target = Vec3::new(40.0, ground, -60.0);
    let from = target + Vec3::new(0.0, 30.0, 1.0);
    let mut app = app(&gpu, land, Sector::ORIGIN, from, target);
    settled(&mut app);
    let relief = app.world().resource::<Relief>();
    let height = relief
        .height(Position::new(Sector::ORIGIN, target))
        .unwrap();
    assert!((height - ground).abs() < 0.1, "{height} {ground}");

    // A thin plate is seen when it is a little over the ground, and hidden when under it.
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let blue = scene.add_material(Material {
        base_color: [0.0, 0.0, 1.0, 1.0],
        ..Material::default()
    });
    let plate = Mesh::cuboid(Vec3::new(0.5, 0.02, 0.5), blue);
    let plate = MeshInstance(scene.add_mesh(&plate).unwrap());
    let plate = app.world_mut().spawn((plate, Transform::IDENTITY)).id();
    for (over, is_seen) in [(0.6, true), (-0.6, false)] {
        let mut place = app.world_mut().get_mut::<Transform>(plate).unwrap();
        *place = Transform::at(target.with_y(height + over));
        let [r, _, b, _] = settled(&mut app).at(SIZE[0] / 2, SIZE[1] / 2);
        assert_eq!(b > r.saturating_add(40), is_seen, "{over}: {r} {b}");
    }
}

#[test]
fn lamps_light_the_land_and_nothing_else_changes() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    let ground = |x: f32, z: f32| Hills.height(f64::from(x) + 2560.0, f64::from(z) + 2560.0);
    let target = Vec3::new(40.0, ground(40.0, -60.0), -60.0);
    let from = target + Vec3::new(0.0, 60.0, 1.0);
    let mut app = app(&gpu, land, Sector::ORIGIN, from, target);
    let mut sun = app.world_mut().resource_mut::<Sun>();
    sun.color = [0.0; 3];
    sun.ambient = [0.02; 3];
    let dark = settled(&mut app);
    let light = PointLight {
        color: [1.0, 0.0, 0.0],
        strength: 40.0,
        range: 15.0,
        ..PointLight::default()
    };
    let lamp = Transform::at(target + Vec3::Y * 5.0);
    let lamp = app.world_mut().spawn((light, lamp)).id();
    let lit = settled(&mut app);
    let middle = [SIZE[0] / 2, SIZE[1] / 2];
    let [was, is] = [&dark, &lit].map(|picture| picture.at(middle[0], middle[1]));
    assert!(is[0] > was[0].saturating_add(60), "{was:?} {is:?}");
    // Nothing changes outside of the ball that the light reaches, which is 55 m away.
    let slope = (15.0_f32 / 55.0).asin().tan();
    let half = (Camera::default().fov_y / 2.0).tan();
    let reach = (slope / half * SIZE[1] as f32 / 2.0) as u32 + 2;
    for (i, (a, b)) in (0..).zip(dark.pixels.iter().zip(&lit.pixels)) {
        let [x, y] = [i % SIZE[0], i / SIZE[0]];
        let far = x.abs_diff(middle[0]).max(y.abs_diff(middle[1]));
        assert!(far < reach || a == b, "{x} {y}: {a:?} {b:?}");
    }
    app.world_mut().despawn(lamp);
    assert!(settled(&mut app).pixels == dark.pixels);
}

/// Only ground close to the water gets dark.
#[test]
fn ground_is_wet_as_high_as_waves_reach() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    let height = Hills.height(2600.0, 2500.0);
    let target = Vec3::new(40.0, height, -60.0);
    let from = target + Vec3::new(0.0, 60.0, 1.0);
    let mut app = app(&gpu, land, Sector::ORIGIN, from, target);
    let middle = |app: &mut App, level| {
        *app.world_mut().resource_mut::<WetGround>() = WetGround { level, reach: 1.0 };
        let [r, g, _, _] = settled(app).at(SIZE[0] / 2, SIZE[1] / 2);
        u32::from(r) + u32::from(g)
    };
    let dry = middle(&mut app, height - 3.0);
    let wet = middle(&mut app, height - 0.1);
    assert!(wet * 10 < dry * 9, "{wet} {dry}");
    app.world_mut().insert_resource(WetGround::default());
    let [r, g, _, _] = settled(&mut app).at(SIZE[0] / 2, SIZE[1] / 2);
    assert_eq!(u32::from(r) + u32::from(g), dry);
}

#[test]
fn land_can_have_a_material_that_knows_its_layers() {
    let Some(gpu) = Gpu::for_test() else { return };
    let folder = tempfile::tempdir().unwrap();
    let land = cook_at(folder.path(), Sector::ORIGIN);
    let from = Vec3::new(-300.0, 900.0, 200.0);
    let mut app = app(
        &gpu,
        land,
        Sector::ORIGIN,
        from,
        Vec3::new(-300.0, 0.0, 0.0),
    );
    app.insert_resource(WaitsForKinds);
    let plain = settled(&mut app);
    // Its own light: red as a number of the material says, green for rock, blue in the south.
    let wgsl = "fn surface(at: Pixel) -> Surface {
        var out: Surface;
        out.normal = at.normal;
        out.light = vec3f(own_number(at.material, 0u), at.layers_1.y, step(0.0, at.uv.y));
        return out;
    }";
    let mut scene = app.world_mut().resource_mut::<Scene>();
    let kind = Kind {
        name: "land".into(),
        wgsl: wgsl.into(),
        ..Kind::default()
    };
    let kind = scene.add_kind(kind).unwrap();
    // Not the first one, so that its number is used.
    scene.add_material(Material::default());
    let material = scene.add_material(Material {
        kind,
        ..Material::default()
    });
    scene.set_words(material, &[1.0_f32.to_bits()]);
    app.insert_resource(LandMaterial(Some(material)));
    let own = Picture::take(&mut app, SIZE);
    assert_eq!(holes(&own), 0);
    assert!(own.pixels.iter().all(|p| p[0] > 200));
    let blue = |p: &[u8; 4]| p[2] > 128;
    let south = own.pixels.iter().filter(|p| blue(p)).count();
    assert!((1..own.pixels.len()).contains(&south));
    let rock = own.pixels.iter().filter(|p| p[1] > 128).count();
    assert!((1..own.pixels.len()).contains(&rock));
    // And back to its colours.
    app.insert_resource(LandMaterial(None));
    assert!(Picture::take(&mut app, SIZE).pixels == plain.pixels);
}
