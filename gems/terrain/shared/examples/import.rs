//! Turns an export of Astra Terrain into land.
//!
//! ```sh
//! cargo run --release -p ae-gem-terrain --example import -- export/land.json assets/land
//! ```
//!
//! In Astra Terrain, set the engine of the node Export World to Godot.

use std::time::Instant;

use ae_gem_terrain::{Export, cook};
use astra_engine::prelude::*;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = paths.as_slice() else {
        return Err("give the .json file of the export and a new folder".into());
    };
    let start = Instant::now();
    let export = Export::open(from)?;
    // The middle of the land comes to the origin.
    let half = export.area(Sector::ORIGIN).size.map(|n| n as i32 / 2);
    let area = export.area(Sector::new(-half[0], -half[1]));
    cook(&export, area, export.scale(), to)?;
    let [width, depth] = area.size;
    println!(
        "{width} x {depth} sectors in {:.1} s",
        start.elapsed().as_secs_f32()
    );
    Ok(())
}
