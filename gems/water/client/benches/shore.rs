//! GPU frame times around one breaking wave on the island in the sea example.
//! Run with `cargo bench -p ae-gem-water-client --bench shore`.
//! Append `-- geometry` for only the terrain comparison, without a GPU.

use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use ae_gem_terrain_client::*;
use ae_gem_water_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

#[path = "../examples/land/mod.rs"]
#[allow(dead_code)]
mod land;

const SIZE: [u32; 2] = [2560, 1440];
const FRAMES: usize = 150;

// Find the zero contour on a north-south section of this beach.
fn crossing(height: impl Fn(f32) -> f32) -> f32 {
    let (mut low, mut high) = (1344.0, 1472.0);
    assert!(height(low) > 0.0 && height(high) < 0.0);
    for _ in 0..16 {
        let mid = (low + high) * 0.5;
        if height(mid) > 0.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

// Try storing just heights relative to sea level in f16 at three spacings.
// The island's sea level is zero. Match the diagonal used by Relief.
fn contact(relief: &Relief, x: f32, z: f32, spacing: f32) -> f32 {
    let grid = Vec2::new(x, z) / spacing;
    let cell = grid.floor();
    let corner = |offset| {
        let point: Vec2 = (cell + offset) * spacing;
        let position = Position::new(Sector::ORIGIN, Vec3::new(point.x, 0.0, point.y));
        let height = relief.height(position).expect("within the island page");
        half::f16::from_f32(height).to_f32()
    };
    let [u, v] = (grid - cell).to_array();
    let [a, b, c, d] = [Vec2::ZERO, Vec2::X, Vec2::Y, Vec2::ONE].map(corner);
    if u > v {
        a + (b - a) * u + (d - b) * v
    } else {
        a + (c - a) * v + (d - c) * u
    }
}

// Compare the smoothed bed with the level-zero triangles. Measure how far
// a 20 cm rise travels along the local incoming direction on the bed.
fn beach_profile(bed: &Bed, fitted: &Bed, island: &Land) -> std::io::Result<()> {
    let page = PageId::at(
        Position::new(Sector::ORIGIN, Vec3::new(0.0, 0.0, 1408.0)),
        0,
    );
    let mut relief = Relief::new(island.scale());
    relief.insert(page, &island.read(page)?);
    let mut errors = Vec::new();
    let mut fitted_errors = Vec::new();
    let mut fitted_offsets = Vec::new();
    let mut offsets = Vec::new();
    let mut trials = [8.0, 4.0, 2.0].map(|spacing| (spacing, Vec::new()));
    let mut distances = Vec::new();
    for i in 0..=60 {
        let x = i as f32 * 0.5;
        let at = |z| Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z));
        let terrain = |z| relief.height(at(z)).expect("section within the page");
        let bottom = |z| -bed.coast(at(z), 0.0).depth;
        for j in 0..=512 {
            let z = 1344.0 + j as f32 * 0.25;
            let height = bottom(z);
            if height.abs() <= 0.3 {
                errors.push((height - terrain(z)).abs());
                fitted_errors.push((fitted.coast(at(z), 0.0).depth + terrain(z)).abs());
            }
        }
        let z = crossing(bottom);
        let coast = crossing(terrain);
        offsets.push((z - coast).abs());
        let fitted_z = crossing(|z| -fitted.coast(at(z), 0.0).depth);
        fitted_offsets.push((fitted_z - coast).abs());
        for (spacing, offsets) in &mut trials {
            let candidate = crossing(|z| contact(&relief, x, z, *spacing));
            offsets.push((candidate - coast).abs());
        }
        let foot = at(z);
        let way = bed.coast(foot, 0.0).towards.normalize();
        let direction = Vec3::new(way.x, 0.0, way.y);
        let distance = (1..=1000)
            .map(|n| n as f32 * 0.01)
            .find(|&d| bed.coast(foot + direction * d, 0.0).depth <= -0.2)
            .expect("20 cm rise on the island");
        distances.push(distance);
    }
    let trials =
        trials.map(|(step, values)| (format!("shore offset in z, {step} m triangles"), values));
    let current = [
        ("bed error", errors),
        ("fitted bed error", fitted_errors),
        ("fitted shore offset in z", fitted_offsets),
        ("shore offset in z", offsets),
        ("run for 20 cm rise", distances),
    ]
    .map(|(name, values)| (name.to_owned(), values));
    for (name, mut values) in current.into_iter().chain(trials) {
        values.sort_by(f32::total_cmp);
        let n = values.len();
        let median = (values[(n - 1) / 2] + values[n / 2]) * 0.5;
        println!(
            "{name} ({n} points) min {:.4} m  median {:.4} m  max {:.4} m",
            values[0],
            median,
            values[n - 1]
        );
    }
    Ok(())
}

// Measure the front of the shared surf alone. Project each half-metre edge
// onto the incoming direction. Negative spacing means the lip has folded.
fn face_angles(bed: &Bed, wind: f32) {
    let waves = Waves::of(&Sea {
        wind: [0.8 * wind, 0.6 * wind],
        ..Sea::default()
    });
    let surf = waves.surf();
    let mut angles = Vec::new();
    let mut folds = 0;
    let mut least = 0.5_f32;
    for x in 0..12 {
        for z in 0..60 {
            let p = Position::new(
                Sector::ORIGIN,
                Vec3::new(4.0 * x as f32, 0.0, 1396.0 + 0.5 * z as f32),
            );
            let coast = bed.coast(p, 0.0);
            if !(0.12..=1.8).contains(&coast.depth) {
                continue;
            }
            let way = coast.towards.normalize();
            let q = p + Vec3::new(way.x, 0.0, way.y) * 0.5;
            let next = bed.coast(q, 0.0);
            for step in 0..700 {
                let time = Moment::after(Duration::from_millis(step * 50));
                let a = surf.lift(&coast, p, time, 0.0);
                let b = surf.lift(&next, q, time, 0.0);
                let drop = a.height - b.height;
                if drop > 0.025 {
                    let run = 0.5 + b.aside - a.aside;
                    least = least.min(run);
                    folds += usize::from(run < 0.0);
                    angles.push(drop.atan2(run).to_degrees());
                }
            }
        }
    }
    angles.sort_by(f32::total_cmp);
    let n = angles.len();
    println!(
        "{wind} m/s, {n} front edges, {folds} folds, min spacing {least:.3} m, angle p99 {:.2}°, max {:.2}°",
        angles[(n * 99).div_ceil(100) - 1],
        angles[n - 1]
    );
}

fn frame(app: &mut App, gpu: &Gpu, time: Duration, spray: f32) -> f64 {
    app.world_mut().resource_mut::<SeaTime>().0 = time;
    app.world_mut().resource_mut::<WaterLook>().spray = spray;
    Picture::take(app, SIZE);
    // Passes can overlap. The timer starts at the first timestamp in the frame.
    let times = app.world().resource::<RenderGraph>().times(gpu);
    assert!(!times.is_empty(), "no GPU timestamps");
    times.iter().map(|(_, range)| range[1]).fold(0.0, f64::max)
}

fn measure(app: &mut App, gpu: &Gpu) {
    for _ in 0..1000 {
        app.frame(Duration::ZERO);
        Picture::take(app, [64, 36]);
        if app.world().resource::<Terrain>().is_settled() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(app.world().resource::<Terrain>().is_settled());
    for _ in 0..12 {
        frame(app, gpu, Duration::from_millis(97_350), 1.0);
    }
    let mut samples = [[0.0; 3]; FRAMES];
    for (i, sample) in samples.iter_mut().enumerate() {
        let time = Duration::from_millis(96_250) + Duration::from_secs_f64(i as f64 / 60.0);
        // Same wave and lighting for both pictures. Alternate which goes first.
        app.frame(Duration::ZERO);
        for index in [i % 2, 1 - i % 2] {
            sample[index] = frame(app, gpu, time, index as f32);
        }
        sample[2] = sample[1] - sample[0];
    }
    for (i, label) in ["off", "on", "paired change"].into_iter().enumerate() {
        let mut values = samples.map(|sample| sample[i]);
        values.sort_by(f64::total_cmp);
        let median = (values[FRAMES / 2 - 1] + values[FRAMES / 2]) * 0.5;
        let p99 = values[(99 * FRAMES).div_ceil(100) - 1];
        println!("{label:>14}  median {median:6.3} ms  p99 {p99:6.3} ms");
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = tempfile::tempdir()?;
    let island = land::cook_island(folder.path())?;
    let first = -land::SECTORS / 2;
    let size = [land::SECTORS as u32 + 1; 2];
    let bed = Bed::cook(Sector::new(first, first), size, 0.0, |place| {
        let at = place - Position::default();
        land::height(f64::from(at.x), f64::from(at.z)) as f32
    })?;
    let mut fitted = bed.clone();
    land::fit_beach(&island, &mut fitted)?;
    beach_profile(&bed, &fitted, &island)?;
    let bed = fitted;
    if std::env::args().any(|arg| arg == "geometry") {
        for wind in [7.0, 12.0, 16.0, 22.0] {
            face_angles(&bed, wind);
        }
        return Ok(());
    }
    let gpu = Gpu::headless()?;
    println!("{}  {SIZE:?}  {FRAMES} pairs per view", gpu.summary());
    let mut app = App::new();
    app.add_gem(TerrainGem::new(island))
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem::default())
        .add_gem(WaterGem)
        .add_gem(WaterViewGem)
        .add_gem(SceneGem)
        .insert_resource(bed)
        .insert_resource(Clouds::CUMULUS);
    Picture::set_up(&mut app, &gpu);
    let world = app.world_mut();
    if !world.resource_mut::<RenderGraph>().time_passes(&gpu) {
        return Err("GPU timestamps unavailable".into());
    }
    world.resource_mut::<Sun>().direction = sun_direction(17.0, 45.0, 10.0);
    world.resource_mut::<Atmosphere>().haze = 2.0;
    let camera = world.spawn((Camera::default(), Transform::IDENTITY)).id();
    for (height, down) in [(1.35, 9.0_f32), (8.0, 60.0)] {
        let eye = Position::new(Sector::ORIGIN, Vec3::new(0.0, height, 1408.0));
        let place = Transform {
            rotation: Quat::from_rotation_y(284_f32.to_radians())
                * Quat::from_rotation_x(-down.to_radians()),
            ..Transform::at(eye.local)
        };
        app.world_mut()
            .entity_mut(camera)
            .insert((eye.sector, place));
        for speed in [7.0, 12.0] {
            app.world_mut().resource_mut::<Sea>().wind = [0.8 * speed, 0.6 * speed];
            app.run_ticks(1)?;
            let reach = app.world().resource::<Waves>().surf().climbs();
            app.insert_resource(WetGround { level: 0.0, reach });
            println!("Eye {height} m, wind {speed} m/s");
            measure(&mut app, &gpu);
        }
    }
    Ok(())
}
