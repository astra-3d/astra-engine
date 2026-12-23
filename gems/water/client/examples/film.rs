//! Pictures of the beach in the `sea` example at moments that follow each other, on one sheet, and
//! what each pass costs. For judging the look of water in motion without a window.
//!
//! ```sh
//! cargo run --release -p ae-gem-water-client --example film -- --out sheet.png
//! cargo run --release -p ae-gem-water-client --example film -- --out sheet.png --view above \
//!     --from 20 --every 0.5 --count 12 --columns 4 --size 640x360 --wind 12 --hour 17
//! cargo run --release -p ae-gem-water-client --example film -- --times --size 2560x1440
//! ```
//!
//! The views are `eye`, `sea`, `low`, `feet`, `above`, `far` and `open`, or `--at x,height,z --around
//! DEGREES --down DEGREES`. `--land FOLDER` keeps the cooked island there for the next time.
//! `--walk x,z` moves the camera by so many metres per second. `--boat x,z` puts a boat there.
//! `--zoom 4` is a longer lens, and `--clear` takes the clouds away. `--formula` shows the shore
//! without the water that flows, and `--dry` leaves out all water, to see what it costs.

use std::error::Error;
use std::time::Duration;

use ae_gem_atmosphere_client::*;
use ae_gem_clouds_client::*;
use ae_gem_terrain_client::*;
use ae_gem_water_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem};

#[path = "land/mod.rs"]
#[allow(dead_code)]
mod land;

/// The name, the place, and where it looks in degrees: around, and down.
const VIEWS: [(&str, [f32; 3], [f32; 2]); 7] = [
    ("eye", [0.0, 1.7, 1_408.0], [262.0, 11.0]),
    ("sea", [0.0, 1.7, 1_403.0], [212.0, 10.0]),
    ("low", [0.0, 0.8, 1_411.0], [236.0, 3.0]),
    ("feet", [0.0, 1.7, 1_408.0], [240.0, 38.0]),
    ("above", [0.0, 9.0, 1_412.0], [284.0, 62.0]),
    ("far", [0.0, 22.0, 1_380.0], [240.0, 22.0]),
    ("open", [0.0, 6.0, 3_600.0], [200.0, 10.0]),
];

const STEP: Duration = Duration::from_nanos(16_666_667);

fn text(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}

fn number(name: &str, otherwise: f32) -> Result<f32, Box<dyn Error>> {
    Ok(text(name).map_or(Ok(otherwise), |text| text.parse())?)
}

fn size(name: &str, otherwise: [u32; 2]) -> Result<[u32; 2], Box<dyn Error>> {
    let Some(text) = text(name) else {
        return Ok(otherwise);
    };
    let (w, h) = text.split_once('x').ok_or("a size looks like 640x360")?;
    Ok([w.parse()?, h.parse()?])
}

fn main() -> Result<(), Box<dyn Error>> {
    let own = tempfile::tempdir()?;
    let kept = text("--land").map(std::path::PathBuf::from);
    let folder = kept.as_deref().unwrap_or(own.path());
    let (land, bed) = (folder.join("land"), folder.join("sea.bed"));
    if !bed.is_file() {
        std::fs::create_dir_all(&land)?;
        let island = land::cook_island(&land)?;
        let first = -land::SECTORS / 2;
        let side = [land::SECTORS as u32 + 1; 2];
        let mut cooked = Bed::cook(Sector::new(first, first), side, 0.0, |place| {
            let at = place - Position::default();
            land::height(f64::from(at.x), f64::from(at.z)) as f32
        })?;
        land::fit_beach(&island, &mut cooked)?;
        cooked.save(&bed)?;
    }
    let (island, bed) = (Land::open(&land)?, Bed::open(&bed)?);

    let name = text("--view").unwrap_or("eye".into());
    let view = VIEWS.iter().find(|view| view.0 == name);
    let &(_, mut at, [around, down]) = view.ok_or("there is no such view")?;
    if let Some(text) = text("--at") {
        let parts: Vec<f32> = text.split(',').map(str::parse).collect::<Result<_, _>>()?;
        at = parts.try_into().map_err(|_| "a place has three numbers")?;
    }
    let (around, down) = (number("--around", around)?, number("--down", down)?);
    let (wind, hour) = (number("--wind", 7.0)?, number("--hour", 17.0)?);
    let (from, every) = (number("--from", 20.0)?, number("--every", 0.5)?);
    let count = number("--count", 12.0)?.max(1.0) as u32;
    let columns = (number("--columns", 4.0)?.max(1.0) as u32).min(count);
    let shot = size("--size", [640, 360])?;

    let has = |name: &str| std::env::args().any(|arg| arg == name);
    let gpu = Gpu::headless()?;
    let mut app = App::new();
    app.add_gem(TerrainGem::new(island))
        .add_gem(AtmosphereGem)
        .add_gem(CloudGem::default())
        .add_gem(WaterGem)
        .add_gem(FloatGem)
        .add_gem(SceneGem)
        .insert_resource(bed)
        .insert_resource(if has("--clear") {
            Clouds {
                coverage: 0.0,
                ..Clouds::CUMULUS
            }
        } else if wind < 10.0 {
            Clouds::CUMULUS
        } else {
            Clouds::BROKEN
        });
    if !has("--dry") {
        app.add_gem(WaterViewGem);
    }
    Picture::set_up(&mut app, &gpu);
    let world = app.world_mut();
    world.resource_mut::<Sun>().direction = sun_direction(hour, 45.0, 10.0);
    world.resource_mut::<Atmosphere>().haze = 2.0;
    world.resource_mut::<Sea>().wind = [0.8 * wind, 0.6 * wind];
    if let Some(mut look) = world.get_resource_mut::<WaterLook>() {
        look.flows = !has("--formula");
    }
    let eye = Position::new(Sector::ORIGIN, Vec3::from(at));
    let place = Transform {
        rotation: Quat::from_rotation_y(around.to_radians())
            * Quat::from_rotation_x(-down.to_radians()),
        ..Transform::at(eye.local)
    };
    let camera = Camera {
        fov_y: Camera::default().fov_y / number("--zoom", 1.0)?,
        ..Default::default()
    };
    let camera = world.spawn((camera, eye.sector, place)).id();
    if let Some(at) = text("--boat") {
        let (x, z) = at
            .split_once(',')
            .ok_or("a boat is at a place like 0,1430")?;
        let at = Vec3::new(x.parse()?, 0.0, z.parse()?);
        let at = Position::new(Sector::ORIGIN, at);
        land::boat::launch(world, at, 1.2, [0.45, 0.06, 0.04]);
    }
    app.run_ticks(1)?;
    let reach = app.world().resource::<Waves>().surf().climbs();
    app.insert_resource(WetGround { level: 0.0, reach });
    while !app.world().resource::<Terrain>().is_settled() {
        app.frame(Duration::ZERO);
        Picture::take(&mut app, [64, 36]);
        std::thread::sleep(Duration::from_millis(2));
    }
    // What is simulated has to run for a while before the first picture.
    let lead = number("--lead", 9.0)?.min(from);
    if let Some(mut time) = app.world_mut().get_resource_mut::<SeaTime>() {
        time.0 = Duration::from_secs_f32(from - lead);
    }
    for _ in 0..(lead * 30.0) as u32 {
        app.frame(STEP * 2);
        Picture::take(&mut app, [64, 36]);
    }

    if std::env::args().any(|arg| arg == "--times") {
        return times(&mut app, &gpu, shot);
    }
    let steps = (every * 60.0).round().max(1.0) as u32;
    let rows = count.div_ceil(columns);
    let mut sheet = Picture {
        size: [shot[0] * columns, shot[1] * rows],
        pixels: vec![[0; 4]; (shot[0] * columns * shot[1] * rows) as usize],
    };
    let walk = text("--walk").unwrap_or("0,0".into());
    let (x, z) = walk.split_once(',').ok_or("a way looks like 1,-2")?;
    let walk = Vec3::new(x.parse()?, 0.0, z.parse()?) * STEP.as_secs_f32();
    let step = |app: &mut App| {
        app.frame(STEP);
        let mut camera = app.world_mut().entity_mut(camera);
        let mut place = camera.get_mut::<Transform>().expect("it was given one");
        place.translation += walk;
    };
    for i in 0..count {
        for _ in 1..steps {
            step(&mut app);
            Picture::take(&mut app, [64, 36]);
        }
        step(&mut app);
        let picture = Picture::take(&mut app, shot);
        let corner = [i % columns * shot[0], i / columns * shot[1]];
        for (y, row) in picture.pixels.chunks_exact(shot[0] as usize).enumerate() {
            let start = (corner[1] as usize + y) * sheet.size[0] as usize + corner[0] as usize;
            sheet.pixels[start..start + row.len()].copy_from_slice(row);
        }
    }
    let out = text("--out").unwrap_or("sheet.png".into());
    sheet.save(&out)?;
    println!("{out}");
    Ok(())
}

/// Every pass over some frames, and the whole frame. In every second frame time stands still, so
/// that what flows does not have to be worked out. Passes overlap, so only the difference between
/// whole frames says what that costs.
fn times(app: &mut App, gpu: &Gpu, size: [u32; 2]) -> Result<(), Box<dyn Error>> {
    const FRAMES: usize = 200;
    let mut graph = app.world_mut().resource_mut::<RenderGraph>();
    if !graph.time_passes(gpu) {
        return Err("this GPU cannot measure passes".into());
    }
    let mut passes: Vec<(&str, Vec<f64>)> = vec![("whole frame", vec![])];
    let mut wholes = [vec![], vec![]];
    for frame in 0..FRAMES + 20 {
        let runs = frame % 2 == 0;
        app.frame(if runs { STEP } else { Duration::ZERO });
        Picture::take(app, size);
        let times = app.world().resource::<RenderGraph>().times(gpu);
        if frame < 20 {
            continue;
        }
        let end = times.iter().map(|(_, range)| range[1]).fold(0.0, f64::max);
        wholes[usize::from(runs)].push(end);
        if !runs {
            continue;
        }
        passes[0].1.push(end);
        for (name, [start, end]) in times {
            match passes.iter_mut().find(|pass| pass.0 == name) {
                Some(pass) => pass.1.push(end - start),
                None => passes.push((name, vec![end - start])),
            }
        }
    }
    println!("{}, {size:?}, {FRAMES} frames", gpu.summary());
    let [paused, running] = wholes;
    let mut more: Vec<f64> = running.iter().zip(&paused).map(|(a, b)| a - b).collect();
    more.sort_by(f64::total_cmp);
    println!(
        "{:>28}  median {:6.3} ms",
        "time that goes on costs",
        more[more.len() / 2]
    );
    for (name, mut all) in passes {
        all.sort_by(f64::total_cmp);
        let part = |part: f64| all[((all.len() - 1) as f64 * part) as usize];
        println!(
            "{name:>28}  median {:6.3}  p99 {:6.3} ms",
            part(0.5),
            part(0.99)
        );
    }
    Ok(())
}
