//! From land to files and back.

use std::io::Result;
use std::path::Path;

use ae_gem_terrain::*;
use astra_engine::prelude::*;

/// Hills that go on without end.
struct Hills;

impl Ground for Hills {
    fn height(&self, x: f64, z: f64) -> f32 {
        ((x / 190.0).sin() * 60.0 + (z / 130.0).cos() * 40.0 + (x * z / 9e4).sin() * 9.0) as f32
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let rock = ((x + z) / 77.0).sin().max(0.0) as f32;
        let road = f32::from((x % 300.0) < 9.0);
        [1.0 - rock, rock, 0.0, 0.0, 0.0, 0.0, road, 0.0]
    }
}

impl Source for Hills {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}

const AREA: Area = Area {
    first: Sector::new(-2, 6),
    size: [3, 2],
};

fn side(line: usize) -> usize {
    line * (PAGE_QUADS + 1)
}

/// The right edge of one page and the left edge of the next, or bottom and top.
fn edges_meet(one: &Page, two: &Page, is_right: bool) -> bool {
    let [quads, half] = [PAGE_QUADS, WEIGHT_QUADS];
    let same = |quads: usize, equal: &dyn Fn(usize, usize) -> bool| {
        (0..=quads).all(|i| {
            if is_right {
                equal(i * (quads + 1) + quads, i * (quads + 1))
            } else {
                equal(quads * (quads + 1) + i, i)
            }
        })
    };
    same(quads, &|a, b| {
        one.heights[a] == two.heights[b] && one.normals[a] == two.normals[b]
    }) && same(half, &|a, b| {
        one.weights[0][a] == two.weights[0][b] && one.weights[1][a] == two.weights[1][b]
    })
}

#[test]
fn pages_meet_and_hold_the_heights_of_the_source() {
    let folder = tempfile::tempdir().unwrap();
    let scale = Scale::for_range(-110.0, 110.0);
    cook(&Hills, AREA, scale, folder.path()).unwrap();
    let land = Land::open(folder.path()).unwrap();
    assert_eq!(land.scale(), scale);

    let corner = PageId::of_sector(AREA.first);
    for level in 0..=2 {
        let count = 1 << (2 - level);
        let id = |x, z| PageId {
            level,
            x: (corner.x << (2 - level)) + x,
            z: (corner.z << (2 - level)) + z,
        };
        let spacing = f64::from(SPACING) * f64::from(1 << level);
        for (x, z) in (0..count * 3).flat_map(|x| (0..count * 2).map(move |z| (x, z))) {
            let page = land.read(id(x, z)).unwrap();
            if x + 1 < count * 3 {
                assert!(edges_meet(&page, &land.read(id(x + 1, z)).unwrap(), true));
            }
            if z + 1 < count * 2 {
                assert!(edges_meet(&page, &land.read(id(x, z + 1)).unwrap(), false));
            }
            for (i, j) in [(0, 0), (31, 90), (128, 128)] {
                let at = |page: i64, i: usize| (page as f64 * 128.0 + i as f64) * spacing;
                let expected = Hills.height(at(x, i), at(z, j));
                let height = scale.metres(page.heights[side(j) + i]);
                assert!(
                    (height - expected).abs() <= scale.step,
                    "{height} {expected}"
                );
            }
        }
        assert!(!land.contains(id(-1, 0)) && !land.contains(id(0, count * 2)));
    }
}

#[test]
fn coarse_pages_are_level_where_there_is_no_land() {
    let folder = tempfile::tempdir().unwrap();
    let scale = Scale::for_range(-110.0, 110.0);
    let land = cook(&Hills, AREA, scale, folder.path()).unwrap();
    let middle = Position::new(AREA.first, Vec3::ZERO);
    let last = land.read(PageId::at(middle, LEVELS - 1)).unwrap();
    let empty = scale.number(scale.empty);
    let level = last.heights.iter().filter(|&&h| h == empty).count();
    // At most 3 of the 32 × 32 sectors in it have land.
    assert!((16_000..16_641).contains(&level), "{level}");
    assert!(last.range[0] < empty && last.range[1] > empty);
}

#[test]
fn a_folder_with_something_in_it_is_left_alone() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("mine.txt"), "mine").unwrap();
    let scale = Scale::for_range(0.0, 1.0);
    assert!(cook(&Hills, AREA, scale, folder.path()).is_err());
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 1);
}

#[test]
fn damaged_files_are_errors() {
    let folder = tempfile::tempdir().unwrap();
    assert!(Land::open(folder.path()).is_err());
    let one = Area {
        size: [1, 1],
        ..AREA
    };
    cook(&Hills, one, Scale::for_range(-110.0, 110.0), folder.path()).unwrap();
    let index = folder.path().join("land.index");
    let bytes = std::fs::read(&index).unwrap();
    for bad in [
        &bytes[..4],
        &bytes[..15],
        &bytes[..bytes.len() - 1],
        b"something else",
    ] {
        std::fs::write(&index, bad).unwrap();
        assert!(Land::open(folder.path()).is_err());
    }
    std::fs::write(&index, bytes).unwrap();
    let land = Land::open(folder.path()).unwrap();
    std::fs::write(folder.path().join("2_-2_6.land"), [0; 500]).unwrap();
    assert!(land.read(PageId::of_sector(one.first)).is_err());
}

const BLACK: f64 = -30.0;
const WHITE: f64 = 250.0;

/// What Astra Terrain writes for a plane that rises to the east and falls to the south, with
/// rock in its northern half.
fn export(folder: &Path, engine: &str, world: f64, size: usize, count: usize, shared: bool) {
    let step = size - usize::from(shared);
    let last = ((count - 1) * step + size - 1) as f64;
    let write = |name: &str, depth, bytes: &[u8]| {
        let file = std::fs::File::create(folder.join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, size as u32, size as u32);
        encoder.set_color(png::ColorType::Grayscale);
        encoder.set_depth(depth);
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(bytes).unwrap();
    };
    let mut tiles = Vec::new();
    for (j, i) in (0..count).flat_map(|j| (0..count).map(move |i| (j, i))) {
        let samples = || (0..size * size).map(|k| (i * step + k % size, j * step + k / size));
        let value = |(x, z)| (plane(x as f64 / last, z as f64 / last) - BLACK) / (WHITE - BLACK);
        let heights =
            samples().flat_map(|at| ((value(at) * 65_535.0).round() as u16).to_be_bytes());
        let rock = samples().map(|(_, z)| if (z as f64) < last / 2.0 { 255 } else { 0 });
        let names = [
            format!("land_x{i}_y{j}.png"),
            format!("land_rock_x{i}_y{j}.png"),
        ];
        write(
            &names[0],
            png::BitDepth::Sixteen,
            &heights.collect::<Vec<u8>>(),
        );
        write(&names[1], png::BitDepth::Eight, &rock.collect::<Vec<u8>>());
        tiles.push(format!(
            r#"{{ "corner": [0.0, 0.0, 0.0], "heights": "{}", "rock": "{}", "texture": "t.png" }}"#,
            names[0], names[1]
        ));
    }
    let text = format!(
        r#"{{ "engine": "{engine}", "world_metres": {world}, "samples_per_tile": {size},
        "tiles_share_edges": {shared}, "metres_per_sample": 1.0, "black_metres": {BLACK},
        "white_metres": {WHITE}, "objects": "land_objects.csv", "tiles": [{}] }}"#,
        tiles.join(",")
    );
    std::fs::write(folder.join("land.json"), text).unwrap();
}

fn plane(east: f64, south: f64) -> f64 {
    100.0 + east * 120.0 - south * 90.0
}

#[test]
fn an_export_of_astra_terrain_keeps_its_heights_and_masks() {
    // Tiles larger and smaller than a sector, with and without common edges.
    for (world, size, count, shared) in [(3000.0, 257, 2, true), (2048.0, 65, 5, false)] {
        let [from, to] = [(); 2].map(|()| tempfile::tempdir().unwrap());
        export(from.path(), "Godot", world, size, count, shared);
        let export = Export::open(from.path().join("land.json")).unwrap();
        let area = export.area(Sector::new(4, -1));
        assert_eq!(area.size, [(world / 1024.0).ceil() as u32; 2]);
        let scale = export.scale();
        let land = cook(&export, area, scale, to.path()).unwrap();
        for sector in area.sectors() {
            let page = land.read(PageId::of_sector(sector)).unwrap();
            for (i, j) in [(0, 0), (77, 5), (128, 40), (64, 128)] {
                let at =
                    |n: i32, i: usize| (f64::from(n) * 1024.0 + i as f64 * 8.0).min(world) / world;
                let (east, south) = (at(sector.x - 4, i), at(sector.z + 1, j));
                let height = scale.metres(page.heights[side(j) + i]);
                let expected = plane(east, south) as f32;
                assert!(
                    (height - expected).abs() < 0.05,
                    "{sector:?} {i} {j}: {height} {expected}"
                );
                if i % 2 == 0 && j % 2 == 0 && (south - 0.5).abs() > 0.03 {
                    let weights = page.weights[0][(j / 2) * (WEIGHT_QUADS + 1) + i / 2];
                    let rock = south < 0.5;
                    let expected = if rock { [0, 255, 0, 0] } else { [255, 0, 0, 0] };
                    assert_eq!(weights, expected, "{sector:?} {i} {j}");
                }
            }
        }
    }
}

#[test]
fn exports_that_cannot_be_used_say_why() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("land.json");
    export(folder.path(), "Unity", 1000.0, 33, 1, true);
    let error = Export::open(&path).unwrap_err().to_string();
    assert!(
        error.contains("Unity") && error.contains("Godot"),
        "{error}"
    );

    export(folder.path(), "Godot", 1000.0, 33, 1, true);
    let export = Export::open(&path).unwrap();
    std::fs::write(folder.path().join("land_rock_x0_y0.png"), "no picture").unwrap();
    let to = tempfile::tempdir().unwrap();
    let error = cook(
        &export,
        export.area(Sector::ORIGIN),
        export.scale(),
        to.path(),
    );
    let error = error.unwrap_err().to_string();
    assert!(error.contains("land_rock_x0_y0.png"), "{error}");
    assert!(
        Land::open(to.path()).is_err(),
        "half of the land is not land"
    );
}

#[test]
fn a_manifest_cannot_name_files_elsewhere() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("land.json");
    export(folder.path(), "Godot", 1000.0, 33, 1, true);
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("land_x0", "../land_x0")).unwrap();
    let export = Export::open(&path).unwrap();
    let to = tempfile::tempdir().unwrap();
    let error = cook(
        &export,
        export.area(Sector::ORIGIN),
        export.scale(),
        to.path(),
    );
    assert!(
        error
            .unwrap_err()
            .to_string()
            .contains("not the name of a file")
    );
}
