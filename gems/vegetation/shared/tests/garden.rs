//! Plants that are painted, saved, and grown.

use ae_gem_terrain::*;
use ae_gem_vegetation::*;
use astra_engine::math::Vec3A;
use astra_engine::prelude::*;

const AREA: Area = Area {
    first: Sector::new(-1, -1),
    size: [2, 2],
};

fn at(x: f32, z: f32) -> Position {
    Position::new(Sector::ORIGIN, Vec3::new(x, 0.0, z))
}

fn kind(id: u8) -> PlantKind {
    PlantKind {
        id,
        models: vec!["a.glb".into(), "b.glb".into()],
        ..PlantKind::default()
    }
}

/// All plants of a kind around the corner of four sectors, by their places from there.
fn all(garden: &Garden, land: &Land, kind: &PlantKind) -> Vec<(Vec3A, Placed)> {
    let mut grower = Grower::new(garden.clone(), Some(land.clone()));
    let mut all = Vec::new();
    for (x, z) in (-2..2).flat_map(|z| (-2..2).map(move |x| (x, z))) {
        let cell = CellId { size: 3, x, z };
        let sector = cell.sector();
        let middle = Vec3A::new(sector.x as f32 + 0.5, 0.0, sector.z as f32 + 0.5) * 1024.0;
        let placed = grower.cell(kind, cell).unwrap();
        all.extend(
            placed
                .into_iter()
                .map(|p| (p.matrix.translation + middle, p)),
        );
    }
    all
}

#[test]
fn a_brush_plants_erases_and_goes_back() {
    let folder = tempfile::tempdir().unwrap();
    let scale = Scale::for_range(-100.0, 400.0);
    let land = Land::create(folder.path().join("land"), scale, AREA).unwrap();
    let kinds = vec![
        kind(3),
        PlantKind {
            gap: 0.0,
            ..kind(4)
        },
    ];
    let place = folder.path().join("plants");
    let garden = Garden::create(&place, kinds.clone()).unwrap();
    let mut gardener = Gardener::new(garden.clone(), Some(land.clone()));
    // Over the corner of four sectors.
    let corner = at(-512.0, -512.0);
    for _ in 0..30 {
        gardener
            .paint(corner, 20.0, &kinds[..1], 1.0, Onto::Land)
            .unwrap();
    }
    assert!(gardener.finish());
    let first = all(&garden, &land, &kinds[0]);
    let wanted = std::f32::consts::PI * 4.0 * kinds[0].density;
    let count = first.len() as f32;
    assert!(
        (count - wanted).abs() < wanted * 0.05,
        "{count} of {wanted}"
    );
    for (i, (a, _)) in first.iter().enumerate() {
        assert!(a.length() < 20.1 && a.y.abs() < 0.1, "{a}");
        let mut others = first[..i].iter();
        assert!(others.all(|(b, _)| a.distance(*b) > 0.47));
    }
    // Land that is shaped takes them along.
    let mut sculptor = Sculptor::new(land.clone());
    let brush = LandBrush {
        radius: 60.0,
        soft: 0.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    sculptor.touch(corner, &brush, Tool::Raise(50.0)).unwrap();
    let raised = all(&garden, &land, &kinds[0]);
    assert_eq!(raised.len(), first.len());
    assert!(raised.iter().all(|(p, _)| p.y > 1.0));

    // They are the same after a restart, and other kinds are left alone.
    gardener
        .put_one(at(-520.0, -520.0), &kinds[1], Onto::Land)
        .unwrap();
    gardener.finish();
    garden.save().unwrap();
    assert!(!garden.is_unsaved());
    let again = Garden::open(&place).unwrap();
    assert_eq!(all(&again, &land, &kinds[0]), raised);
    gardener.erase(corner, 30.0, &kinds[..1], 1.0).unwrap();
    gardener.finish();
    assert_eq!(all(&garden, &land, &kinds[0]).len(), 0);
    assert_eq!(all(&garden, &land, &kinds[1]).len(), 1);
    assert!(gardener.step(true));
    assert_eq!(all(&garden, &land, &kinds[0]).len(), raised.len());
    assert!(gardener.step(false));
    assert_eq!(all(&garden, &land, &kinds[0]).len(), 0);
    assert!(gardener.step(true) && gardener.step(true) && gardener.step(true));
    assert!(!gardener.step(true));
    garden.save().unwrap();
    // Nothing is left of files without plants.
    assert_eq!(std::fs::read_dir(&place).unwrap().count(), 1);
}

#[test]
fn plants_grow_where_they_like_it() {
    let folder = tempfile::tempdir().unwrap();
    let scale = Scale::for_range(-100.0, 400.0);
    let land = Land::create(folder.path().join("land"), scale, AREA).unwrap();
    let mut sculptor = Sculptor::new(land.clone());
    let corner = at(-512.0, -512.0);
    let brush = LandBrush {
        radius: 40.0,
        soft: 0.0,
        strength: 1.0,
        ..LandBrush::default()
    };
    for _ in 0..20 {
        sculptor.touch(corner, &brush, Tool::Paint(2)).unwrap();
    }
    let grass = PlantKind {
        grows: true,
        density: 20.0,
        gap: 1.0,
        ..kind(0)
    };
    let garden = Garden::create(folder.path().join("plants"), vec![grass.clone()]).unwrap();
    let full = all(&garden, &land, &grass);
    // 1024 × 1024 m, with 20 on 100 m².
    assert!(
        (full.len() as f32 - 209_715.0).abs() < 1500.0,
        "{}",
        full.len()
    );
    assert_eq!(all(&garden, &land, &grass), full);
    // Smaller cells have the same ones.
    let mut grower = Grower::new(garden.clone(), Some(land.clone()));
    let mut count = |size: u8, side: i64| {
        let ids = (0..side).flat_map(|z| (0..side).map(move |x| CellId { size, x, z }));
        ids.map(|id| grower.cell(&grass, id).unwrap().len())
            .sum::<usize>()
    };
    assert_eq!(count(3, 1), count(0, 8));

    let sand = PlantKind {
        layers: vec![2],
        ..grass.clone()
    };
    let own = all(&garden, &land, &sand);
    assert!(own.len() > 700 && own.len() < 1300, "{}", own.len());
    assert!(own.iter().all(|(p, _)| p.length() < 46.0));
    let clumps = PlantKind {
        clumps: 0.5,
        ..grass.clone()
    };
    let part = all(&garden, &land, &clumps).len() as f32 / full.len() as f32;
    assert!((0.35..0.65).contains(&part), "{part}");

    let mut gardener = Gardener::new(garden.clone(), Some(land.clone()));
    let kinds = [grass.clone()];
    gardener.erase(corner, 30.0, &kinds, 1.0).unwrap();
    gardener.finish();
    let less = all(&garden, &land, &grass);
    assert!(less.iter().all(|(p, _)| p.length() > 26.0));
    assert!(full.len() - less.len() > 400);
    gardener.let_grow(corner, 40.0, &kinds).unwrap();
    assert_eq!(all(&garden, &land, &grass), full);
}

#[test]
fn plants_stand_on_other_things_and_are_moved() {
    let folder = tempfile::tempdir().unwrap();
    let own = kind(1);
    let garden = Garden::create(folder.path().join("plants"), vec![own.clone()]).unwrap();
    let mut gardener = Gardener::new(garden.clone(), None);
    let mut roof = |at: Position| {
        (at.local.x < 3.0).then_some(Surface::Other {
            y: 7.0,
            up: Vec3::Y,
        })
    };
    let on = Onto::Any(&mut roof);
    gardener
        .paint(at(0.0, 0.0), 6.0, std::slice::from_ref(&own), 1.0, on)
        .unwrap();
    let mut grower = Grower::new(garden.clone(), None);
    let cell = |x: f32| CellId {
        size: 3,
        x: 2 + (x / 256.0).floor() as i64,
        z: 2,
    };
    let mut found = |x: f32| grower.cell(&own, cell(x)).unwrap();
    let before = [found(-1.0), found(1.0)].concat();
    assert!(!before.is_empty() || gardener.finish());
    for plant in &before {
        let place = plant.matrix.translation;
        assert!(place.y == 7.0 && place.x < 3.0);
    }
    let place = at(100.0, 10.0);
    gardener
        .put_one(
            place,
            &own,
            Onto::Any(&mut |_| {
                Some(Surface::Other {
                    y: 2.0,
                    up: Vec3::Y,
                })
            }),
        )
        .unwrap();
    let taken = gardener.take(at(101.0, 10.0), 3.0).unwrap().unwrap();
    assert!(gardener.take(at(101.0, 10.0), 3.0).unwrap().is_none());
    let ground = &mut |_| {
        Some(Surface::Other {
            y: 4.0,
            up: Vec3::Y,
        })
    };
    gardener
        .put_back(taken, at(-300.0, 10.0), Onto::Any(ground))
        .unwrap();
    let moved = found(-300.0);
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].matrix.translation, Vec3A::new(-300.0, 4.0, 10.0));
}

#[test]
fn damaged_files_are_found() {
    let folder = tempfile::tempdir().unwrap();
    let own = kind(1);
    let garden = Garden::create(folder.path().join("a"), vec![own.clone()]).unwrap();
    let mut gardener = Gardener::new(garden.clone(), None);
    let on = Onto::Any(&mut |_| {
        Some(Surface::Other {
            y: 4.0,
            up: Vec3::Y,
        })
    });
    gardener.put_one(at(0.0, 0.0), &own, on).unwrap();
    garden.save().unwrap();
    let file = folder.path().join("a/0_0.plants");
    let bytes = std::fs::read(&file).unwrap();
    for bytes in [&bytes[..bytes.len() / 2], b"nothing", &[]] {
        std::fs::write(&file, bytes).unwrap();
        let mut grower = Grower::new(Garden::open(garden.folder()).unwrap(), None);
        let cell = CellId {
            size: 0,
            x: 16,
            z: 16,
        };
        assert!(grower.cell(&own, cell).is_err());
    }
}
