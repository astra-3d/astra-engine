//! Heights and rays on land that is loaded.

use ae_gem_terrain::*;
use astra_engine::prelude::*;

const SCALE: Scale = Scale {
    floor: -200.0,
    step: 1.0 / 64.0,
    empty: 0.0,
};

fn hill(x: f32, z: f32) -> f32 {
    (x / 90.0).sin() * 50.0 + (z / 60.0).cos() * 30.0 + (x / 7.0).sin() * 2.0
}

/// A page whose heights follow a function of the way from the middle of `sector`.
fn page(id: PageId, sector: Sector, height: impl Fn(f32, f32) -> f32) -> Page {
    let corner = id.corner_from(sector);
    let spacing = id.size() / PAGE_QUADS as f32;
    let mut page = Page::flat(0);
    page.range = [u16::MAX, 0];
    for (i, number) in page.heights.iter_mut().enumerate() {
        let (x, z) = ((i % 129) as f32 * spacing, (i / 129) as f32 * spacing);
        *number = SCALE.number(height(corner.x + x, corner.z + z));
        page.range = [page.range[0].min(*number), page.range[1].max(*number)];
    }
    page
}

/// Three by three sectors: fine in the middle, one level coarser around it.
fn relief(middle: Sector) -> Relief {
    let mut relief = Relief::new(SCALE);
    for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
        let sector = PageId::of_sector(Sector::new(middle.x + x, middle.z + z));
        for child in sector.children().unwrap() {
            if (x, z) == (0, 0) {
                for child in child.children().unwrap() {
                    relief.insert(child, &page(child, middle, hill));
                }
            } else {
                relief.insert(child, &page(child, middle, hill));
            }
        }
    }
    relief
}

/// Numbers without a pattern, from 0 to 1.
fn numbers() -> impl FnMut() -> f32 {
    let mut state = 12_345_u32;
    move || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1 << 24) as f32
    }
}

#[test]
fn heights_are_those_of_the_finest_page() {
    let far = Sector::new(976_563, -976_563);
    let relief = relief(far);
    let height = |x, z| relief.height(Position::new(far, Vec3::new(x, 0.0, z)));
    for (x, z) in [(0.0, 0.0), (100.0, -44.0), (-512.0, 510.0), (-900.0, 600.0)] {
        assert!((height(x, z).unwrap() - hill(x, z)).abs() < 0.01, "{x} {z}");
    }
    // Between the corners it is flat, on the triangle that is drawn.
    let middle = (hill(0.0, 0.0) + hill(2.0, 2.0)) / 2.0;
    assert!((height(1.0, 1.0).unwrap() - middle).abs() < 0.02);
    assert_eq!(height(2_000.0, 0.0), None);
}

#[test]
fn rays_meet_the_ground_where_small_steps_do() {
    for sector in [Sector::ORIGIN, Sector::new(976_563, -976_563)] {
        let relief = relief(sector);
        let mut next = numbers();
        let mut hits = 0;
        for _ in 0..400 {
            let mut across = |size: f32| (next() - 0.5) * size;
            let start = Vec3::new(across(1_800.0), 0.0, across(1_800.0));
            let direction = Vec3::new(across(2.0), across(1.0) - 0.4, across(2.0)).normalize();
            let ground = relief.height(Position::new(sector, start)).unwrap();
            let from = Position::new(
                sector,
                start.with_y(ground + 3.0 + across(4.0).abs() * 30.0),
            );
            let hit = relief
                .cast(from, direction, 1_500.0)
                .map(|hit| (hit - from).length());

            let step = 0.05;
            let is_below = |i: &i32| {
                let place = from + direction * (*i as f32 * step);
                relief
                    .height(place)
                    .is_some_and(|height| height > place.local.y + 0.01)
            };
            let expected = (0..30_000).find(is_below).map(|i| i as f32 * step);
            match (hit, expected) {
                (Some(hit), Some(expected)) => {
                    hits += 1;
                    // A ray that only touches the ground can pass for a miss in one of them.
                    let height = relief.height(from + direction * hit).unwrap();
                    let over = (from + direction * hit).local.y - height;
                    assert!(over.abs() < 0.02, "{over} over the ground");
                    assert!(hit <= expected + 0.1, "{hit} {expected}");
                }
                (None, Some(expected)) => panic!("went through the ground at {expected}"),
                _ => {}
            }
        }
        assert!(hits > 200, "{hits}");
    }
}

#[test]
fn rays_along_edges_and_straight_down_meet_the_ground() {
    let relief = relief(Sector::ORIGIN);
    for (x, z) in [
        (0.0, 0.0),
        (256.0, 128.0),
        (-512.0, 512.0),
        (3.0, 3.0),
        (-700.0, 4.0),
    ] {
        let from = Position::new(Sector::ORIGIN, Vec3::new(x, 500.0, z));
        let hit = relief
            .cast(from, Vec3::NEG_Y, 1_000.0)
            .expect("straight down");
        assert!((hit.local.y - relief.height(from).unwrap()).abs() < 0.01);
        for direction in [
            Vec3::X,
            Vec3::NEG_X,
            Vec3::Z,
            Vec3::NEG_Z,
            Vec3::new(1.0, 0.0, 1.0),
        ] {
            let direction = direction * 0.5 + Vec3::NEG_Y;
            let hit = relief
                .cast(from, direction, 2_000.0)
                .expect("along an edge");
            assert!((hit.local.y - relief.height(hit).unwrap()).abs() < 0.02);
        }
    }
    let up = Position::new(Sector::ORIGIN, Vec3::Y * 500.0);
    assert_eq!(relief.cast(up, Vec3::Y, 1e5), None);
    assert_eq!(relief.cast(up, Vec3::ZERO, 1e5), None);
}
