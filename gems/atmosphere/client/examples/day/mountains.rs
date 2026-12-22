//! Land made from noise, as in the example `land` of the terrain gem.

use std::io::Result;

use ae_gem_terrain_client::*;

/// A number from 0 to 1 for every corner of a grid, and smooth ones between them.
fn noise(x: f64, z: f64) -> f64 {
    let corner = |x: f64, z: f64| {
        let mut n = (x as i64 as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        n = (n ^ (z as i64 as u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        n = (n ^ (n >> 29)).wrapping_mul(0x94D0_49BB_1331_11EB);
        (n >> 40) as f64 / (1_u64 << 24) as f64
    };
    let (left, top) = (x.floor(), z.floor());
    let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    let (across, down) = (ease(x - left), ease(z - top));
    let row = |z| corner(left, z) * (1.0 - across) + corner(left + 1.0, z) * across;
    row(top) * (1.0 - down) + row(top + 1.0) * down
}

/// Rough where it is high, and smooth in valleys.
pub struct Mountains;

impl Ground for Mountains {
    fn height(&self, x: f64, z: f64) -> f32 {
        let (mut sum, mut length, mut height) = (0.0, 3_000.0, 900.0);
        // Rough where it is high, and smooth in valleys.
        let mut rough = 1.0;
        for i in 0..11 {
            let away = f64::from(i) * 91.7;
            let ridge = 1.0 - (noise(x / length + away, z / length - away) * 2.0 - 1.0).abs();
            sum += ridge * ridge * height * rough;
            rough = (ridge * ridge * rough * 1.6).min(1.0);
            length *= 0.47;
            height *= 0.45;
        }
        sum as f32 - 250.0
    }

    fn layers(&self, x: f64, z: f64) -> [f32; 8] {
        let height = self.height(x, z);
        let slope = |other: f32| (other - height) / 6.0;
        let steep = slope(self.height(x + 6.0, z)).hypot(slope(self.height(x, z + 6.0)));
        let part = |from: f32, to: f32, v: f32| ((v - from) / (to - from)).clamp(0.0, 1.0);
        let rock = part(0.55, 0.85, steep);
        let snow = part(620.0, 760.0, height) * (1.0 - rock);
        let patches = noise(x / 160.0, z / 160.0) as f32;
        let forest = part(0.5, 0.6, patches) * part(450.0, 350.0, height) * (1.0 - rock);
        [1.0 - rock - snow, rock, 0.0, snow, forest, 0.0, 0.0, 0.0]
    }
}

impl Source for Mountains {
    type Ground<'a> = Self;

    fn ground(&self, _: [f64; 2], _: f64) -> Result<Self> {
        Ok(Self)
    }
}
