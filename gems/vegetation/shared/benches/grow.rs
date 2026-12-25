//! What it costs to find out which plants stand in a cell.

use std::time::Instant;

use ae_gem_terrain::{Area, Land, Scale};
use ae_gem_vegetation::{CellId, Garden, Gardener, Grower, Onto, PlantKind};
use astra_engine::prelude::*;

fn main() {
    let folder = tempfile::tempdir().unwrap();
    let area = Area {
        first: Sector::ORIGIN,
        size: [1, 1],
    };
    let scale = Scale::for_range(-100.0, 400.0);
    let land = Land::create(folder.path().join("land"), scale, area).unwrap();
    let grass = PlantKind {
        grows: true,
        density: 1000.0,
        gap: 0.1,
        layers: vec![0],
        ..PlantKind::default()
    };
    let garden = Garden::create(folder.path().join("plants"), vec![grass.clone()]).unwrap();
    let mut grower = Grower::new(garden.clone(), Some(land.clone()));
    let cells = |side: i64| (0..side).flat_map(move |z| (0..side).map(move |x| (x, z)));
    let start = Instant::now();
    let count: usize = cells(16)
        .map(|(x, z)| grower.cell(&grass, CellId { size: 0, x, z }).unwrap().len())
        .sum();
    let time = start.elapsed().as_secs_f64();
    println!(
        "grown: {count} in {:.1} ms, {:.1} million in a second",
        time * 1e3,
        count as f64 / time / 1e6
    );

    let painted = PlantKind {
        id: 1,
        grows: false,
        ..grass
    };
    let mut gardener = Gardener::new(garden.clone(), Some(land));
    let at = Position::new(Sector::ORIGIN, Vec3::ZERO);
    let start = Instant::now();
    let (mut worst, mut strokes) = (0.0_f64, 0);
    for i in 0..60 {
        let at = at + Vec3::X * i as f32 * 5.0;
        let start = Instant::now();
        gardener
            .paint(at, 20.0, std::slice::from_ref(&painted), 0.3, Onto::Land)
            .unwrap();
        worst = worst.max(start.elapsed().as_secs_f64() * 1e3);
        strokes += 1;
    }
    let mean = start.elapsed().as_secs_f64() * 1e3 / f64::from(strokes);
    println!("a touch with 20 m and 1000 on 100 m²: {mean:.1} ms, the longest {worst:.1} ms");
    let start = Instant::now();
    garden.save().unwrap();
    println!("saved in {:.1} ms", start.elapsed().as_secs_f64() * 1e3);
}
