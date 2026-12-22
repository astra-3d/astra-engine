//! From any land to files.

use std::io::Result;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::files::in_sector;
use crate::page::{HEIGHT_SIDE, SECTOR_LEVEL, WEIGHT_SIDE};
use crate::{LAYERS, LEVELS, Land, PAGE_QUADS, Page, PageId, SPACING, Scale};

/// A rectangle of sectors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    /// The one with the lowest coordinates.
    pub first: Sector,
    /// How many there are along x and z.
    pub size: [u32; 2],
}

impl Area {
    /// The sectors in it.
    pub fn sectors(self) -> impl Iterator<Item = Sector> {
        let [width, depth] = self.size.map(|n| n as i32);
        let place = move |z| (0..width).map(move |x| (x, z));
        (0..depth)
            .flat_map(place)
            .map(move |(x, z)| Sector::new(self.first.x + x, self.first.z + z))
    }
}

/// Land around one sector.
///
/// Places are in metres from the corner of the [`Area`] with the lowest x and z. The same
/// place has to give the same answer whichever sector was asked for, or edges will not meet.
pub trait Ground {
    /// The height in metres.
    fn height(&self, x: f64, z: f64) -> f32;

    /// How much there is of each of the [`LAYERS`], from 0 to 1. The first four share the
    /// ground, and each of the others lies on top of those before it.
    fn layers(&self, x: f64, z: f64) -> [f32; LAYERS.len()];
}

/// Land that can be cooked. Several threads ask at the same time.
pub trait Source: Sync {
    /// What it gives for a sector.
    type Ground<'a>: Ground
    where
        Self: 'a;

    /// Gets the land of a square, and a few metres around it. `corner` is its corner with the
    /// lowest x and z, and `side` the length of its sides.
    ///
    /// # Errors
    ///
    /// If it cannot be read.
    fn ground(&self, corner: [f64; 2], side: f64) -> Result<Self::Ground<'_>>;
}

/// Writes the land of an area into a folder, which must be empty or not exist yet.
///
/// # Errors
///
/// If the folder has something in it, or if reading the source or writing fails.
pub fn cook<S: Source>(
    source: &S,
    area: Area,
    scale: Scale,
    folder: impl AsRef<Path>,
) -> Result<Land> {
    let folder = folder.as_ref();
    std::fs::create_dir_all(folder)?;
    if std::fs::read_dir(folder)?.next().is_some() {
        let text = format!("{} is not empty", folder.display());
        return Err(std::io::Error::other(text));
    }
    let land = Land::new(folder.into(), scale, area.sectors());
    let empty = scale.number(scale.empty);
    let first = PageId::of_sector(area.first);

    for_each(area.sectors(), |sector| {
        let sector = PageId::of_sector(sector);
        let side = f64::from(SECTOR_SIZE);
        let corner = [sector.x - first.x, sector.z - first.z].map(|n| n as f64 * side);
        let ground = source.ground(corner, side)?;
        let ids = in_sector(sector);
        let mut pages: Vec<Option<Page>> = vec![None; ids.len()];
        // From the finest to the coarsest.
        for (i, id) in ids.iter().enumerate().rev() {
            pages[i] = Some(if id.level == 0 {
                let along = |n: i64, first: i64| (n - (first << SECTOR_LEVEL)) as f64;
                let side = f64::from(id.size());
                let corner = [along(id.x, first.x) * side, along(id.z, first.z) * side];
                sample(&ground, corner, scale)
            } else {
                Page::above([1, 2, 3, 4].map(|k| pages[4 * i + k].as_ref()), empty)
            });
        }
        let pages: Vec<Page> = pages.into_iter().flatten().collect();
        land.write(sector, &pages)
    })?;
    for level in SECTOR_LEVEL + 1..LEVELS {
        for_each(land.level(level), |&id| {
            let mut below = [const { None }; 4];
            for (page, id) in below.iter_mut().zip(id.children().into_iter().flatten()) {
                if land.contains(id) {
                    *page = Some(land.read(id)?);
                }
            }
            let page = Page::above(below.each_ref().map(Option::as_ref), empty);
            land.write(id, &[page])
        })?;
    }
    land.write_index()?;
    Ok(land)
}

/// Works through the items on all cores, and stops at the first error.
fn for_each<T: Send>(
    items: impl Iterator<Item = T> + Send,
    work: impl Fn(T) -> Result<()> + Sync,
) -> Result<()> {
    let items = Mutex::new(items);
    let failed = AtomicBool::new(false);
    let run = || -> Result<()> {
        while !failed.load(Ordering::Relaxed) {
            let Some(item) = items.lock().expect("no panic while held").next() else {
                break;
            };
            work(item).inspect_err(|_| failed.store(true, Ordering::Relaxed))?;
        }
        Ok(())
    };
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads).map(|_| scope.spawn(run)).collect();
        let results = threads.into_iter().map(|thread| match thread.join() {
            Ok(result) => result,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        // All of them are waited for, whatever the first says.
        results.fold(Ok(()), Result::and)
    })
}

/// A page of level 0.
fn sample(ground: &impl Ground, [x0, z0]: [f64; 2], scale: Scale) -> Page {
    let spacing = f64::from(SPACING);
    let mut page = Page::flat(0);
    // One more height on each side, for the slopes at the edges.
    let side = HEIGHT_SIDE + 2;
    let place = |i: usize| (i as f64 - 1.0) * spacing;
    let heights: Vec<f32> = (0..side * side)
        .map(|i| ground.height(x0 + place(i % side), z0 + place(i / side)))
        .collect();
    for z in 0..HEIGHT_SIDE {
        for x in 0..HEIGHT_SIDE {
            let at = |dx: usize, dz: usize| heights[(z + dz) * side + x + dx];
            let slope = |low: f32, high: f32| (low - high) / (2.0 * SPACING);
            let up = Vec3::new(slope(at(0, 1), at(2, 1)), 1.0, slope(at(1, 0), at(1, 2)));
            let up = up.normalize_or(Vec3::Y) * 127.0;
            let i = z * HEIGHT_SIDE + x;
            page.heights[i] = scale.number(at(1, 1));
            page.normals[i] = [up.x.round() as i8, up.z.round() as i8];
        }
    }
    let spacing = spacing * (PAGE_QUADS / (WEIGHT_SIDE - 1)) as f64;
    for i in 0..WEIGHT_SIDE * WEIGHT_SIDE {
        let (x, z) = ((i % WEIGHT_SIDE) as f64, (i / WEIGHT_SIDE) as f64);
        let weights = weights(ground.layers(x0 + x * spacing, z0 + z * spacing));
        let (first, second) = weights.split_at(4);
        page.weights[0][i] = first.try_into().expect("four");
        page.weights[1][i] = second.try_into().expect("four");
    }
    page.find_range();
    page
}

/// Shares of the ground that add up to 1, as bytes.
fn weights(layers: [f32; 8]) -> [u8; 8] {
    let mut share = layers.map(|v| v.clamp(0.0, 1.0));
    let sum: f32 = share[..4].iter().sum();
    if sum > 0.0 {
        share[..4].iter_mut().for_each(|v| *v /= sum);
    } else {
        share[0] = 1.0;
    }
    for top in 4..8 {
        let cover = share[top];
        share[..top].iter_mut().for_each(|v| *v *= 1.0 - cover);
    }
    share.map(|v| (v * 255.0).round() as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_lie_on_top_of_each_other() {
        assert_eq!(weights([0.0; 8]), [255, 0, 0, 0, 0, 0, 0, 0]);
        let half = weights([0.2, 0.6, 0.0, 0.0, 0.0, 0.0, 0.5, 0.0]);
        assert_eq!(half, [32, 96, 0, 0, 0, 0, 128, 0]);
        let road = weights([1.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0]);
        assert_eq!(road, [0, 0, 0, 0, 0, 0, 255, 0]);
    }
}
