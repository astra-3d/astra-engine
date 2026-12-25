//! Land whose source knows little: fine pages are made from coarse ones.

use std::path::Path;

use ae_gem_terrain::*;
use astra_engine::prelude::*;

/// Mountains, known every 30 m.
struct Coarse;

impl Ground for Coarse {
    fn height(&self, x: f64, z: f64) -> f32 {
        let wave = |v: f64, long: f64| (v / long).sin();
        (wave(x, 900.0) * wave(z, 700.0) * 400.0 + wave(x + z, 210.0) * 40.0) as f32
    }
    fn layers(&self, x: f64, _: f64) -> [f32; 8] {
        let rock = ((x / 300.0).sin() * 0.5 + 0.5) as f32;
        [1.0 - rock, rock, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
    }
}

impl Source for Coarse {
    type Ground<'a> = Self;
    fn spacing(&self) -> f32 {
        30.0
    }
    fn ground(&self, _: [f64; 2], _: f64) -> std::io::Result<Self> {
        Ok(Self)
    }
}

const SIDE: usize = PAGE_QUADS + 1;

fn land(folder: &Path) -> Land {
    let area = Area {
        first: Sector::new(-2, -2),
        size: [4, 4],
    };
    let scale = Scale::for_range(-500.0, 500.0);
    cook(&Coarse, area, scale, folder.join("land")).unwrap()
}

/// All pages that touch the middle of the land meet the ones beside them.
fn assert_pages_meet(land: &Land, level: u8) {
    for (x, z) in (-3..3).flat_map(|z| (-3..3).map(move |x| (x, z))) {
        // The corner in the middle, where four sectors and coarse pages meet.
        let page = |dx: i64, dz: i64| {
            let id = PageId {
                level,
                x: x + dx,
                z: z + dz,
            };
            land.contains(id).then(|| land.read(id).unwrap())
        };
        let Some(one) = page(0, 0) else { continue };
        for (two, is_right) in [(page(1, 0), true), (page(0, 1), false)] {
            let Some(two) = two else { continue };
            for i in 0..SIDE {
                let (a, b) = if is_right {
                    (i * SIDE + PAGE_QUADS, i * SIDE)
                } else {
                    (PAGE_QUADS * SIDE + i, i)
                };
                assert_eq!(
                    one.heights[a], two.heights[b],
                    "level {level}, {x} {z}, {i}"
                );
                assert_eq!(
                    one.normals[a], two.normals[b],
                    "level {level}, {x} {z}, {i}"
                );
            }
        }
    }
}

fn bytes(land: &Land) -> u64 {
    let files = std::fs::read_dir(land.folder()).unwrap();
    files.map(|f| f.unwrap().metadata().unwrap().len()).sum()
}

#[test]
fn fine_land_is_made_and_is_close_to_the_real_one() {
    let folder = tempfile::tempdir().unwrap();
    let land = land(folder.path());
    for level in 0..5 {
        assert_pages_meet(&land, level);
    }
    let mut worst = 0.0_f32;
    let id = PageId {
        level: 0,
        x: 1,
        z: -3,
    };
    let page = land.read(id).unwrap();
    for (i, number) in page.heights.iter().enumerate() {
        let place = |page: i64, i: usize| (page + 8) as f64 * 256.0 + i as f64 * 2.0;
        let real = Coarse.height(place(id.x, i % SIDE), place(id.z, i / SIDE));
        worst = worst.max((land.scale().metres(*number) - real).abs());
    }
    assert!(worst < 3.0, "{worst} m away");
    // 16 km² would need 34 MB if every page was written in full.
    assert!(bytes(&land) < 400_000, "{} bytes", bytes(&land));
}

#[test]
fn strokes_on_made_land_change_nothing_around_them() {
    let folder = tempfile::tempdir().unwrap();
    let land = land(folder.path());
    let all = |land: &Land| -> Vec<(PageId, Page)> {
        let ids = (0..4_u8).flat_map(|level| {
            let count = 8 >> level;
            (-count..count).flat_map(move |z| (-count..count).map(move |x| PageId { level, x, z }))
        });
        ids.filter(|id| land.contains(*id))
            .map(|id| (id, land.read(id).unwrap()))
            .collect()
    };
    let before = all(&land);
    let mut sculptor = Sculptor::new(land.clone());
    let brush = LandBrush {
        radius: 45.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    // Close to a corner of four pages.
    let middle = Vec3::new(-512.0 + 50.0, 0.0, -512.0 - 47.0);
    let at = Position::new(Sector::ORIGIN, middle);
    sculptor.touch(at, &brush, Tool::Raise(90.0)).unwrap();
    assert!(sculptor.finish());
    land.save().unwrap();
    let again = Land::open(land.folder()).unwrap();
    for level in 0..5 {
        assert_pages_meet(&again, level);
    }
    let mut changed = 0;
    for ((id, old), (_, new)) in before.iter().zip(all(&again)) {
        let spacing = id.size() / PAGE_QUADS as f32;
        let corner = id.corner_from(Sector::ORIGIN);
        for i in 0..old.heights.len() {
            let place = Vec3::new((i % SIDE) as f32, 0.0, (i / SIDE) as f32) * spacing;
            let far = (corner + place - middle).length();
            let is_other = old.heights[i] != new.heights[i];
            assert!(!is_other || far <= brush.radius, "{id:?}, {far} m away");
            changed += usize::from(is_other);
        }
    }
    assert!(changed > 1000, "{changed}");
}
