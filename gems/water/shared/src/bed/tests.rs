use super::*;
use crate::STEEPEST;

/// A beach that rises by 5% towards x, with land from x = 0 on.
fn beach(place: Position) -> f32 {
    (place - Position::default()).x * 0.05
}

/// Hills, bays and islands, the same around every sector that is a multiple of 8.
fn islands(place: Position) -> f32 {
    let x = place.sector.x.rem_euclid(8) as f32 * SECTOR_SIZE + place.local.x;
    let z = place.sector.z.rem_euclid(8) as f32 * SECTOR_SIZE + place.local.z;
    let turn = std::f32::consts::TAU / (8.0 * SECTOR_SIZE);
    let hills = (x * turn * 5.0).sin() * (z * turn * 4.0).cos() * 40.0;
    hills + (x * turn * 31.0 + (z * turn * 7.0).sin() * 3.0).sin() * 12.0 - 15.0
}

fn cook(first: Sector, size: [u32; 2], ground: fn(Position) -> f32) -> Bed {
    Bed::cook(first, size, 0.0, ground).unwrap()
}

fn at(x: f32, z: f32) -> Position {
    Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
}

#[test]
fn triangles_follow_the_ground_without_changing_the_waves_path() {
    let mut bed = cook(Sector::new(-1, -1), [3, 3], beach);
    let before = bed.clone();
    let mut heights = vec![0.0; BED_SIDE * BED_SIDE];
    heights[1] = 1.0;
    heights[BED_SIDE] = 2.0;
    heights[BED_SIDE + 1] = 0.5;
    bed.fit_shore(Sector::ORIGIN, 10, heights.into_iter())
        .unwrap();
    assert!(
        !bed.page(Sector::ORIGIN)
            .unwrap()
            .is_same(before.page(Sector::ORIGIN).unwrap())
    );
    for (x, z, h) in [(1.5, 0.5, 0.625), (0.5, 1.5, 1.125), (1.0, 1.0, 0.25)] {
        let p = at(x, z);
        let coast = bed.coast(p, 1.5);
        assert_eq!(bed.height(p), h);
        assert!((coast.depth - (1.5 - h)).abs() < 1e-6);
        assert_eq!(coast.slope, before.coast(p, 1.5).slope);
        assert_eq!(coast.time, before.coast(p, 1.5).time);
    }
    assert_eq!(
        bed.coast(at(-0.5, 0.5), 0.0),
        before.coast(at(-0.5, 0.5), 0.0)
    );
    bed.shelter(at(0.0, 0.0), 80.0);
    assert_eq!(bed.height(at(1.0, 1.0)), 0.25);
    assert_eq!(Bed::from_bytes(&bed.to_bytes()).unwrap(), bed);
}

#[test]
fn shore_triangles_match_across_sectors_and_reject_bad_tiles() {
    let mut bed = cook(Sector::new(-1, -1), [3, 3], |_| 0.0);
    let tile = |h| std::iter::repeat_n(h, BED_SIDE * BED_SIDE);
    assert!(bed.fit_shore(Sector::ORIGIN, 16, tile(0.0)).is_err());
    assert!(bed.fit_shore(Sector::ORIGIN, 2, tile(f32::NAN)).is_err());
    assert!(bed.fit_shore(Sector::ORIGIN, 2, [0.0].into_iter()).is_err());
    bed.fit_shore(Sector::ORIGIN, 11, tile(0.25)).unwrap();
    bed.fit_shore(Sector::new(1, 0), 8, tile(0.25)).unwrap();
    for x in [511.9, 512.0, 512.1] {
        assert!((bed.coast(at(x, 0.0), 0.5).depth - 0.25).abs() < 1e-6);
    }
}

#[test]
fn a_beach_has_the_right_depth_and_shore() {
    let bed = cook(Sector::new(-3, -1), [6, 3], beach);
    for x in [-2_000.0, -900.0, -511.0, -100.0, -37.0, -3.0, 40.0] {
        let place = at(x, 21.0);
        assert!((bed.depth(place, 0.0) + x * 0.05).abs() < 0.01, "{x}");
        assert!((bed.depth(place, 1.5) - 1.5 + x * 0.05).abs() < 0.01, "{x}");
        // It is gentle enough for waves to feel all of it.
        let under = bed.shallow(place, 0.0);
        assert!(
            (under.calm - (-x * 0.05).max(0.0)).abs() < 0.02,
            "{x} {under:?}"
        );
        let slope = if x < 0.0 { -0.05 } else { 0.0 };
        assert!((under.slope[0] - slope).abs() < 0.002 && under.slope[1].abs() < 0.002);
    }
    for x in [-20.0_f32, -100.0, -250.0, -500.0] {
        let shore = bed.shore(at(x, 21.0)).unwrap();
        // The time over a slope, worked out by hand.
        let speed = |x: f32| (9.81 * (0.5 - x * 0.05)).sqrt();
        let time = 2.0 * (speed(x) - speed(0.0)) / (9.81 * 0.05);
        assert!(
            (shore.time - time).abs() < time * 0.04 + 0.2,
            "{x}: {} {time}",
            shore.time
        );
        assert!((shore.towards - Vec2::X).length() < 0.02, "{shore:?}");
        assert_eq!(shore.near > 0.99, x > -300.0, "{shore:?}");
    }
    assert_eq!(bed.shore(at(-650.0, 0.0)), None);
    assert_eq!(bed.shore(at(20.0, 0.0)), None);
}

/// A wave reaches a straight shore everywhere at once, whichever way the grid lies, and goes on
/// over the land.
#[test]
fn a_wave_passes_the_shore_as_one() {
    let slanted = |place: Position| {
        let way = place - Position::default();
        (way.x * 0.9205 + way.z * 0.3907) * 0.05
    };
    let bed = cook(Sector::new(-1, -1), [3, 3], slanted);
    let along = Vec2::new(-0.3907, 0.9205);
    let ahead = Vec2::new(0.9205, 0.3907);
    for away in [-30.0_f32, -10.0, 0.0, 10.0, 25.0] {
        let times: Vec<f32> = (-400..400)
            .map(|i| {
                let place = along * i as f32 + ahead * away;
                let coast = bed.coast(at(place.x, place.y), 0.0);
                assert!((coast.depth + away * 0.05).abs() < 0.02, "{coast:?}");
                assert!((coast.towards - ahead).length() < 0.06, "{coast:?}");
                assert!((coast.slope + ahead * 0.05).length() < 0.003, "{coast:?}");
                coast.time
            })
            .collect();
        let most = times.iter().copied().fold(f32::MIN, f32::max);
        let least = times.iter().copied().fold(f32::MAX, f32::min);
        let allowed = if away == 0.0 { 0.3 } else { 0.35 };
        assert!(most - least < allowed, "{away}: from {least} to {most}");
        assert!(
            (least + most) * away <= 0.0,
            "{away}: from {least} to {most}"
        );
    }
    // Smooth across the border of two sectors.
    for i in 0..100 {
        let z = i as f32 * 10.0 - 500.0;
        let side = |x: i32, local: f32| {
            let local = Vec3::new(local, 0.0, z);
            bed.coast(
                Position {
                    sector: Sector::new(x, 0),
                    local,
                },
                0.0,
            )
        };
        assert_eq!(side(0, 512.0), side(1, -512.0));
    }
}

#[test]
fn waves_feel_gentle_slopes_only() {
    let bed = cook(Sector::new(0, 0), [3, 3], islands);
    for (_, page) in bed.pages() {
        let points = page.points();
        for i in 0..points.len() {
            let [height, calm, ..] = points[i].map(i32::from);
            let depth = (BED_LOWEST * BED_STEPS) as i32 - height;
            assert!(calm - 256 <= depth.max(-256), "{calm} {depth}");
            let most = (STEEPEST * BED_SPACING * BED_STEPS) as i32;
            for (other, is_there) in [
                (i + 1, (i + 1) % BED_SIDE != 0),
                (i + BED_SIDE, i + BED_SIDE < points.len()),
            ] {
                if is_there {
                    let step = (i32::from(points[other][1]) - calm).abs();
                    assert!(step <= most, "{step}");
                }
            }
        }
    }
}

#[test]
fn sectors_agree_whatever_else_is_cooked() {
    let bed = cook(Sector::new(1, 1), [3, 3], islands);
    let mut coasts = 0;
    for (sector, page) in bed.pages() {
        let points = page.points();
        let right = bed.page(Sector::new(sector.x + 1, sector.z));
        let below = bed.page(Sector::new(sector.x, sector.z + 1));
        for i in 0..BED_SIDE {
            if let Some(right) = right {
                let edge = points[i * BED_SIDE + BED_QUADS];
                assert_eq!(edge, right.points()[i * BED_SIDE], "{sector:?} {i}");
                coasts += usize::from(edge[2] > 0);
            }
            if let Some(below) = below {
                let edge = points[BED_QUADS * BED_SIDE + i];
                assert_eq!(edge, below.points()[i], "{sector:?} {i}");
            }
        }
    }
    assert!(coasts > 100, "{coasts}");
    // Alone, and a million kilometres away.
    let alone = cook(Sector::new(2, 2), [1, 1], islands);
    assert_eq!(alone.page(Sector::new(2, 2)), bed.page(Sector::new(2, 2)));
    let far = Sector::new(2 + 976_568, 2 - 976_568);
    let there = cook(far, [1, 1], islands);
    assert_eq!(there.page(far), bed.page(Sector::new(2, 2)));
    // Between points there is no step either.
    for i in 0..200 {
        let z = i as f32 * 5.1 - 512.0;
        let side = |sector, x| {
            let local = Vec3::new(x, 0.0, z);
            let place = Position { sector, local };
            (bed.height(place), bed.shallow(place, 0.3).calm)
        };
        let (a, b) = (Sector::new(1, 2), Sector::new(2, 2));
        assert_eq!(side(a, 512.0), side(b, -512.0));
    }
}

#[test]
fn places_without_a_coast_cost_nothing() {
    let shelf = |place: Position| {
        let bumps = (place.local.x * 0.02).sin() * 30.0;
        if place.sector.x < 5 {
            bumps - 400.0
        } else {
            bumps + 300.0
        }
    };
    let bed = Bed::cook(Sector::new(0, 0), [10, 4], 0.0, shelf).unwrap();
    let full = bed.pages().filter(|(_, page)| !page.is_flat()).count();
    assert!(full <= 8, "{full}");
    assert!(bed.page(Sector::new(1, 1)).is_none());
    let coast = bed.to_bytes().len();
    assert!(coast < 60_000, "{coast}");
    // Beyond all that was cooked, the sea is deep, or there is none.
    let away = Position::new(Sector::new(-50, 9), Vec3::ZERO);
    assert_eq!(bed.depth(away, 0.0), BED_LOWEST);
    assert!(Bed::dry().depth(away, 0.0) < 0.0);
}

#[test]
fn a_file_gives_back_the_same_bed() {
    let bed = cook(Sector::new(-2, 0), [3, 2], islands);
    let folder = std::env::current_exe().unwrap().with_extension("bed");
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("islands.bed");
    bed.save(&path).unwrap();
    assert_eq!(Bed::open(&path).unwrap(), bed);
    // Page by page.
    let file = BedFile::open(&path).unwrap();
    let mut other = file.empty();
    for sector in file.sectors() {
        other.insert(sector, file.read(sector).unwrap().unwrap());
    }
    assert_eq!(other, bed);
    assert_eq!(file.read(Sector::new(70, 0)).unwrap(), None);
    let bytes = bed.to_bytes();
    let each = bytes.len() / bed.pages().count();
    assert!(each < 65_000, "{each} bytes for a sector");
}

#[test]
fn damaged_files_are_refused() {
    let bed = cook(Sector::new(0, 0), [2, 1], islands);
    let bytes = bed.to_bytes();
    assert!(Bed::from_bytes(&bytes).is_ok());
    // Cut off anywhere, and with more at the end.
    for size in (0..200).chain((200..bytes.len()).step_by(997)) {
        assert!(Bed::from_bytes(&bytes[..size]).is_err(), "{size}");
    }
    assert!(Bed::from_bytes(&[&bytes[..], &[0]].concat()).is_err());
    // One wrong bit anywhere.
    for i in (0..200).chain((200..bytes.len()).step_by(991)) {
        let mut wrong = bytes.clone();
        wrong[i] ^= 1 << (i % 8);
        assert!(Bed::from_bytes(&wrong).is_err(), "byte {i}");
    }
}

#[test]
fn numbers_that_cannot_be_are_refused() {
    let with = |point: BedPoint| {
        let mut bed = Bed::deep(0.0);
        bed.insert(Sector::ORIGIN, Page::flat(point));
        Bed::from_bytes(&bed.to_bytes())
    };
    assert!(with(DRY).is_ok());
    assert!(with([MOST_HEIGHT + 1, 0, 0, 0]).is_err());
    assert!(with([0, MOST_CALM + 1, 0, 0]).is_err());
    assert!(with([0, 0, 0, 0x0080]).is_err());
    for level in [f32::NAN, f32::INFINITY, 1e30] {
        assert!(Bed::from_bytes(&Bed::deep(level).to_bytes()).is_err());
    }
    let nowhere = |_: Position| f32::NAN;
    assert!(Bed::cook(Sector::ORIGIN, [1, 1], 0.0, nowhere).is_err());
    assert!(Bed::cook(Sector::ORIGIN, [1, 1], f32::NAN, beach).is_err());
    // Heights beyond all numbers are only very high or low.
    let cliffs = |place: Position| f32::INFINITY * place.local.x.signum();
    assert!(Bed::cook(Sector::ORIGIN, [1, 1], 0.0, cliffs).is_ok());
}

/// From the border between two sectors, the fastest way to land is long and leads through deep
/// water, to a coast that only one of the two looks at.
#[test]
fn sectors_agree_on_the_way_to_the_shore() {
    let channel = |place: Position| match (place - Position::default()).x {
        ..-700.0 => 50.0,
        ..450.0 => -200.0,
        ..700.0 => -0.3,
        _ => 5.0,
    };
    let bed = Bed::cook(Sector::ORIGIN, [2, 1], 0.0, channel).unwrap();
    let [left, right] = [0, 1].map(|x| bed.page(Sector::new(x, 0)).unwrap().points());
    for i in 0..BED_SIDE {
        let edge = left[i * BED_SIDE + BED_QUADS];
        assert_eq!(edge, right[i * BED_SIDE]);
        assert!(edge[2] > 0);
    }
}
