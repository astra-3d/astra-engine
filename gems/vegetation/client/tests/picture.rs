//! Plants around a camera.

use std::path::Path;

use ae_gem_terrain_client::{Area, Land, LandBrush, Scale, Sculptor, TerrainGem, Tool};
use ae_gem_vegetation_client::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Picture, SceneGem, Unfinished, WaitsForKinds};

const SIZE: [u32; 2] = [640, 400];

fn project() -> &'static Path {
    Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../crates/ae-editor/examples/project"
    ))
}

struct Meadow {
    app: App,
    garden: Garden,
    land: Land,
    camera: Entity,
    _folder: tempfile::TempDir,
}

fn kind(id: u8, model: &str) -> PlantKind {
    let model = project().join("models").join(model);
    PlantKind {
        id,
        models: vec![model.display().to_string()],
        density: 40.0,
        gap: 0.5,
        grows: true,
        reach: 60.0,
        ..PlantKind::default()
    }
}

fn start(kinds: Vec<PlantKind>) -> Option<Meadow> {
    let gpu = Gpu::for_test()?;
    let folder = tempfile::tempdir().unwrap();
    let area = Area {
        first: Sector::ORIGIN,
        size: [1, 1],
    };
    let scale = Scale::for_range(-100.0, 400.0);
    let land = Land::create(folder.path().join("land"), scale, area).unwrap();
    let garden = Garden::create(folder.path().join("plants"), kinds).unwrap();
    let mut app = App::new();
    app.add_gem(SceneGem)
        .add_gem(TerrainGem::new(land.clone()))
        .add_gem(VegetationGem::new(garden.clone()));
    // Shaders that are still made in the background would change a picture later.
    app.insert_resource(WaitsForKinds);
    Picture::set_up(&mut app, &gpu);
    let look = Transform::at(Vec3::new(0.0, 3.0, 8.0)).looking_at(Vec3::ZERO);
    let camera = app
        .world_mut()
        .spawn((Camera::default(), look, Sector::ORIGIN))
        .id();
    Some(Meadow {
        app,
        garden,
        land,
        camera,
        _folder: folder,
    })
}

impl Meadow {
    /// Draws until all is there.
    fn draw(&mut self) -> Picture {
        // What has just changed is seen by the first one.
        Picture::take(&mut self.app, SIZE);
        for _ in 0..2000 {
            Picture::take(&mut self.app, SIZE);
            let world = self.app.world();
            // The land has to be there too, or plants stand on ground that is not seen yet.
            if world.resource::<Unfinished>().is_empty() {
                // The renderer learns from a picture how much room it needs.
                for _ in 0..3 {
                    Picture::take(&mut self.app, SIZE);
                }
                return Picture::take(&mut self.app, SIZE);
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("the plants do not come");
    }

    fn count(&self) -> usize {
        self.app.world().resource::<Vegetation>().count()
    }
}

/// How many numbers of pixels are not the same, and by how much at most.
fn differs(a: &Picture, b: &Picture) -> (usize, u8) {
    let pairs = a.pixels.iter().flatten().zip(b.pixels.iter().flatten());
    let far = pairs.map(|(a, b)| a.abs_diff(*b)).filter(|far| *far > 0);
    far.fold((0, 0), |(count, most), far| (count + 1, most.max(far)))
}

/// Where two pictures are not the same: a digit for each 40 x 40 pixels, from 0 to 9.
fn map(a: &Picture, b: &Picture) -> String {
    let [wide, high] = SIZE.map(|v| v as usize);
    let is_other = |x: usize, y: usize| a.pixels[y * wide + x] != b.pixels[y * wide + x];
    let square = |x: usize, y: usize| {
        let all = (0..1600).filter(|i| is_other(x + i % 40, y + i / 40));
        char::from(b'0' + (all.count() * 9).div_ceil(1600) as u8)
    };
    let row = |y| (0..wide).step_by(40).map(|x| square(x, y)).collect();
    let rows: Vec<String> = (0..high).step_by(40).map(row).collect();
    rows.join("\n")
}

fn change(a: &Picture, b: &Picture) -> f32 {
    let pairs = a.pixels.iter().zip(&b.pixels);
    let far = |(a, b): (&[u8; 4], &[u8; 4])| -> f32 {
        (0..3).map(|i| f32::from(a[i].abs_diff(b[i]))).sum()
    };
    pairs.map(far).sum::<f32>() / a.pixels.len() as f32 / 3.0
}

#[test]
fn plants_come_follow_the_ground_and_go() {
    let own = kind(0, "fern.glb");
    let Some(mut meadow) = start(vec![own.clone()]) else {
        return;
    };
    let full = meadow.draw();
    let count = meadow.count();
    // A circle of 60 m, and what else is in the cells at its edge.
    assert!((8_000..12_000).contains(&count), "{count}");
    if let Ok(path) = std::env::var("AE_TEST_PICTURE") {
        full.save(path).unwrap();
    }

    let mut sculptor = Sculptor::new(meadow.land.clone());
    let brush = LandBrush {
        radius: 15.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    let middle = Position::new(Sector::ORIGIN, Vec3::ZERO);
    sculptor.touch(middle, &brush, Tool::Raise(1.0)).unwrap();
    let raised = meadow.draw();
    assert!(change(&full, &raised) > 1.0);
    assert!(meadow.count().abs_diff(count) < 200);

    let mut gardener = Gardener::new(meadow.garden.clone(), Some(meadow.land.clone()));
    let kinds = [own.clone()];
    gardener.erase(middle, 200.0, &kinds, 1.0).unwrap();
    gardener.finish();
    let bare = meadow.draw();
    assert_eq!(meadow.count(), 0);
    assert!(change(&raised, &bare) > 1.0);
    gardener.step(true);
    let again = meadow.draw();
    if differs(&raised, &again) != (0, 0) {
        // This happens only on slow machines. It has to be known which of them is wrong.
        let later = meadow.draw();
        println!("{} plants at first, {} now", count, meadow.count());
        for (name, a, b) in [
            ("raised, later", &raised, &later),
            ("again, later", &again, &later),
            ("full, raised", &full, &raised),
            ("full, again", &full, &again),
            ("bare, again", &bare, &again),
        ] {
            println!("{name}: {:?}\n{}", differs(a, b), map(a, b));
        }
    }
    assert_eq!(differs(&raised, &again), (0, 0));

    // Values of a kind reach all plants, also when their cells get another size.
    let larger = PlantKind {
        size: [2.0, 2.0],
        reach: 150.0,
        ..own.clone()
    };
    assert_ne!(larger.cell_size(), own.cell_size());
    meadow.garden.set_kinds(vec![larger]);
    let large = meadow.draw();
    assert!(change(&again, &large) > 1.0);
    // A circle of 162 m has 33 000, and the cells at its edge reach 180 m further at most.
    let many = meadow.count();
    assert!((30_000..150_000).contains(&many), "{many}");
    meadow.garden.set_kinds(vec![own]);
    let back = meadow.draw();
    assert_eq!(meadow.count(), count);
    assert_eq!(differs(&again, &back), (0, 0));
    meadow.garden.set_kinds(vec![]);
    let none = meadow.draw();
    assert_eq!(differs(&bare, &none), (0, 0));
}

#[test]
fn nothing_jumps_while_cells_come_and_go() {
    let Some(mut meadow) = start(vec![PlantKind {
        reach: 40.0,
        density: 80.0,
        ..kind(0, "fern.glb")
    }]) else {
        return;
    };
    // The camera goes over many edges of cells. If all plants were there from the beginning, the
    // pictures would be the same.
    let far = PlantKind {
        reach: 40.0,
        ..kind(0, "fern.glb")
    };
    assert_eq!(far.cell_size(), 0);
    let mut last = meadow.draw();
    let mut changes = Vec::new();
    for i in 1..120_u8 {
        let camera = meadow.camera;
        let place = Vec3::new(f32::from(i) * 0.5, 6.0, 20.0);
        let mut camera = meadow.app.world_mut().get_mut::<Transform>(camera).unwrap();
        camera.translation = place;
        let next = meadow.draw();
        changes.push(change(&last, &next));
        last = next;
    }
    let worst = changes.iter().copied().fold(0.0, f32::max);
    changes.sort_by(f32::total_cmp);
    let usual = changes[changes.len() / 2];
    assert!(
        usual > 0.0 && worst < usual * 1.6,
        "{worst} and mostly {usual}"
    );
}
