//! Land that is changed with brushes.

use std::path::Path;

use ae_gem_terrain::*;
use astra_engine::prelude::*;

const BRUSH: LandBrush = LandBrush {
    radius: 60.0,
    soft: 0.5,
    falloff: Falloff::Smooth,
    strength: 0.5,
    is_square: false,
};

fn new(folder: &Path, size: [u32; 2]) -> Sculptor {
    let area = Area {
        first: Sector::new(-1, -1),
        size,
    };
    let scale = Scale::for_range(-200.0, 800.0);
    Sculptor::new(Land::create(folder.join("land"), scale, area).unwrap())
}

fn at(x: f32, z: f32) -> Position {
    Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
}

fn height(sculptor: &Sculptor, x: f32, z: f32) -> f32 {
    sculptor.height(at(x, z)).unwrap().unwrap()
}

/// Every page that could have changed, at all levels.
fn pages(land: &Land) -> Vec<(PageId, Page)> {
    let ids = (0..LEVELS).flat_map(|level| {
        let [low, high] = [-520.0, 520.0].map(|v| PageId::at(at(v, v), level));
        (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| PageId { level, x, z }))
    });
    ids.filter(|id| land.contains(*id))
        .map(|id| (id, land.read(id).unwrap()))
        .collect()
}

/// What was made with brushes, as something to cook.
struct Again<'a>(&'a Land);

impl Source for Again<'_> {
    type Ground<'b>
        = AgainGround
    where
        Self: 'b;
    fn ground(&self, corner: [f64; 2], _: f64) -> std::io::Result<AgainGround> {
        let sector = corner.map(|v| (v / 1024.0) as i32 - 1);
        let mut found = Vec::new();
        for (x, z) in (-1..=4).flat_map(|z| (-1..=4).map(move |x| (x, z))) {
            let id = PageId {
                level: 0,
                x: i64::from(sector[0]) * 4 + x,
                z: i64::from(sector[1]) * 4 + z,
            };
            if self.0.contains(id) {
                found.push((id, self.0.read(id)?));
            }
        }
        Ok(AgainGround(found, self.0.scale()))
    }
}

struct AgainGround(Vec<(PageId, Page)>, Scale);

impl AgainGround {
    fn find(&self, x: f64, z: f64) -> Option<(&Page, usize, usize)> {
        // Outside there is nothing, so the nearest place counts.
        let grid = [x, z].map(|v| (v / 2.0).round() as i64 - 512);
        self.0.iter().find_map(|(id, page)| {
            let x = usize::try_from(grid[0] - id.x * 128).ok()?;
            let z = usize::try_from(grid[1] - id.z * 128).ok()?;
            (x <= 128 && z <= 128).then_some((page, x, z))
        })
    }
}

impl Ground for AgainGround {
    fn height(&self, x: f64, z: f64) -> f32 {
        let found = self.find(x, z);
        found.map_or(0.0, |(page, x, z)| self.1.metres(page.heights[z * 129 + x]))
    }
    fn layers(&self, _: f64, _: f64) -> [f32; 8] {
        [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

#[test]
fn shaped_land_is_as_if_it_had_been_cooked() {
    let folder = tempfile::tempdir().unwrap();
    let mut sculptor = new(folder.path(), [2, 2]);
    // Over the corner of four sectors, and in the middle of a page.
    for (x, z) in [(-512.0, -512.0), (-500.0, -470.0), (100.0, -90.0)] {
        for tool in [
            Tool::Raise(37.0),
            Tool::Noise {
                size: 40.0,
                height: 12.0,
                seed: 3,
            },
            Tool::Rain {
                drops: 3.0,
                seed: 1,
            },
            Tool::Slide(0.5),
        ] {
            sculptor.touch(at(x, z), &BRUSH, tool).unwrap();
        }
    }
    sculptor.finish();
    let land = sculptor.land();
    let area = Area {
        first: Sector::new(-1, -1),
        size: [2, 2],
    };
    let cooked = folder.path().join("cooked");
    let cooked = cook(&Again(land), area, land.scale(), cooked).unwrap();
    let mut worst = 0;
    for (id, page) in pages(land) {
        let other = cooked.read(id).unwrap();
        assert_eq!(page.heights, other.heights, "{id:?}");
        assert_eq!((page.range, &page.weights), (other.range, &other.weights));
        // Normals come from heights that are finer than those of the files.
        let pairs = page
            .normals
            .iter()
            .flatten()
            .zip(other.normals.iter().flatten());
        let most = pairs.map(|(a, b)| a.abs_diff(*b)).max().unwrap();
        worst = worst.max(most);
    }
    assert!(worst <= 2, "{worst}");
}

#[test]
fn strokes_are_taken_back_to_the_bit_and_saved() {
    let folder = tempfile::tempdir().unwrap();
    let mut sculptor = new(folder.path(), [2, 2]);
    let before = pages(sculptor.land());
    sculptor
        .touch(at(0.0, 0.0), &BRUSH, Tool::Raise(20.0))
        .unwrap();
    sculptor
        .touch(at(5.0, 0.0), &BRUSH, Tool::Paint(1))
        .unwrap();
    assert!(sculptor.finish() && !sculptor.finish());
    let one = pages(sculptor.land());
    sculptor.touch(at(9.0, 0.0), &BRUSH, Tool::Dig).unwrap();
    sculptor.finish();
    let two = pages(sculptor.land());
    assert!(before != one && one != two);
    assert!(sculptor.step(true) && pages(sculptor.land()) == one);
    assert!(sculptor.step(true) && pages(sculptor.land()) == before);
    assert!(!sculptor.step(true));
    assert!(sculptor.step(false) && sculptor.step(false) && !sculptor.step(false));
    assert!(pages(sculptor.land()) == two);

    // The files say the same, also after more is saved.
    let land = sculptor.land().clone();
    let open = || Land::open(folder.path().join("land")).unwrap();
    assert!(land.is_unsaved() && pages(&open()) == before);
    land.save().unwrap();
    assert!(!land.is_unsaved() && pages(&open()) == two);
    sculptor
        .touch(at(-300.0, 0.0), &BRUSH, Tool::Raise(9.0))
        .unwrap();
    land.save().unwrap();
    land.save().unwrap();
    assert!(pages(&open()) == pages(&land));
}

#[test]
fn tools_do_what_they_say() {
    let folder = tempfile::tempdir().unwrap();
    let mut sculptor = new(folder.path(), [2, 2]);
    let full = LandBrush {
        strength: 1.0,
        soft: 0.0,
        ..BRUSH
    };
    let mut touch = |x: f32, brush: &LandBrush, tool| {
        sculptor.touch(at(x, 0.0), brush, tool).unwrap();
        height(&sculptor, 0.0, 0.0)
    };
    assert_eq!(touch(0.0, &full, Tool::Raise(30.0)), 30.0);
    let to = |to, which| Tool::Flatten { to, which };
    assert_eq!(touch(0.0, &full, to(50.0, Flattens::High)), 30.0);
    assert_eq!(touch(0.0, &full, to(50.0, Flattens::Low)), 50.0);
    assert_eq!(touch(0.0, &full, Tool::Raise(5.0)), 55.0);
    // Three quarters of the way up a step it has begun to be steep.
    let on_step = touch(0.0, &full, Tool::Steps(20.0));
    assert!((on_step - 43.33).abs() < 0.02, "{on_step}");
    assert_eq!(touch(0.0, &full, Tool::Erase), 0.0);
    // Touches that are weaker than a step of the files add up.
    let weak = LandBrush {
        strength: 0.001,
        ..full
    };
    for _ in 0..1_000 {
        touch(0.0, &weak, Tool::Raise(1.0));
    }
    assert!((touch(900.0, &weak, Tool::Smooth) - 1.0).abs() < 0.02);
    // Outside of the land and with values without sense nothing happens.
    let version = sculptor.land().version();
    for (x, radius) in [
        (5_000.0, 50.0),
        (0.0, f32::NAN),
        (0.0, -3.0),
        (f32::NAN, 50.0),
    ] {
        let brush = LandBrush { radius, ..full };
        sculptor
            .touch(at(x, 0.0), &brush, Tool::Raise(1.0))
            .unwrap();
    }
    assert_eq!(sculptor.land().version(), version);
}

#[test]
fn a_ramp_goes_up_evenly_and_sliding_loses_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut sculptor = new(folder.path(), [2, 2]);
    let [mut from, mut to] = [at(-100.0, 0.0), at(100.0, 0.0)];
    (from.local.y, to.local.y) = (0.0, 40.0);
    sculptor.ramp(from, to, 20.0, 0.3).unwrap();
    for (x, goal) in [
        (-100.0, 0.0),
        (-50.0, 10.0),
        (0.0, 20.0),
        (50.0, 30.0),
        (100.0, 40.0),
    ] {
        assert!((height(&sculptor, x, 0.0) - goal).abs() < 0.05, "{x}");
    }
    assert_eq!(height(&sculptor, 0.0, 30.0), 0.0);

    let sum = |s: &Sculptor| -> f64 {
        let page = |id| s.land().read(id).unwrap();
        let ids = pages(s.land())
            .into_iter()
            .map(|p| p.0)
            .filter(|id| id.level == 0);
        ids.flat_map(|id| {
            let heights = page(id).heights;
            // Without the last row and column, which the next page has too.
            (0..128 * 128).map(move |i| f64::from(heights[i / 128 * 129 + i % 128]))
        })
        .sum()
    };
    let before = sum(&sculptor);
    let steep = height(&sculptor, 90.0, 8.0) - height(&sculptor, 90.0, 12.0);
    for _ in 0..10 {
        let tool = Tool::Slide(0.3);
        sculptor.touch(at(60.0, 0.0), &BRUSH, tool).unwrap();
    }
    let after = height(&sculptor, 90.0, 8.0) - height(&sculptor, 90.0, 12.0);
    assert!(after < steep * 0.7, "{steep} {after}");
    let change = (sum(&sculptor) - before) / before;
    assert!(change.abs() < 1e-4, "{change}");
}

#[test]
fn holes_are_in_all_levels_and_can_be_closed() {
    let folder = tempfile::tempdir().unwrap();
    let mut sculptor = new(folder.path(), [2, 2]);
    sculptor
        .touch(at(0.0, 0.0), &BRUSH, Tool::Raise(20.0))
        .unwrap();
    let before = pages(sculptor.land());
    sculptor.touch(at(0.0, 0.0), &BRUSH, Tool::Dig).unwrap();
    let has = |s: &Sculptor| -> Vec<bool> {
        (0..LEVELS)
            .map(|level| {
                let mut pages = pages(s.land()).into_iter().filter(|p| p.0.level == level);
                pages.any(|(_, page)| (0..129 * 129).any(|i| page.is_hole(i)))
            })
            .collect()
    };
    assert!(has(&sculptor)[..4].iter().all(|has| *has));
    // Shaping does not close them.
    sculptor
        .touch(at(0.0, 0.0), &BRUSH, Tool::Raise(1.0))
        .unwrap();
    assert!(has(&sculptor)[0]);
    sculptor
        .touch(at(0.0, 0.0), &BRUSH, Tool::Raise(-1.0))
        .unwrap();
    sculptor.touch(at(0.0, 0.0), &BRUSH, Tool::Fill).unwrap();
    assert!(!has(&sculptor).contains(&true));
    let heights =
        |all: Vec<(PageId, Page)>| -> Vec<_> { all.into_iter().map(|p| p.1.heights).collect() };
    assert_eq!(heights(before), heights(pages(sculptor.land())));
}

#[test]
fn land_of_any_size_is_there_at_once() {
    let folder = tempfile::tempdir().unwrap();
    // 512 × 512 km.
    let start = std::time::Instant::now();
    let mut sculptor = new(folder.path(), [500, 500]);
    println!("made after {:?}", start.elapsed());
    sculptor
        .touch(at(0.0, 0.0), &BRUSH, Tool::Raise(20.0))
        .unwrap();
    sculptor.finish();
    sculptor.land().save().unwrap();
    let files = std::fs::read_dir(folder.path().join("land")).unwrap();
    let bytes: u64 = files.map(|f| f.unwrap().metadata().unwrap().len()).sum();
    println!("{bytes} bytes");
    assert!(bytes < 8_000_000, "{bytes}");
}
