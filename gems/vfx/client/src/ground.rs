//! A fixed surface for a region. Never sample the streaming cache during replay.
use ae_gem_terrain::{PAGE_QUADS, Page, PageId, SPACING, Scale};
use astra_engine_client::prelude::*;
use vfx_spark::HeightField;

/// Install before render startup. The page array is only borrowed at load time.
#[derive(Resource)]
pub struct VfxGround {
    pub(super) origin: Position,
    pub(super) field: HeightField,
    /// Game-defined revision of this exact set of heights.
    pub version: u64,
}

impl VfxGround {
    /// A square of 1 to 4 level-zero pages per side, ordered by x then z.
    /// The first page supplies the low corner. Adjacent edges must agree.
    pub fn new(first: PageId, scale: Scale, pages: &[&Page], version: u64) -> Option<Self> {
        let n = match pages.len() {
            1 => 1,
            4 => 2,
            9 => 3,
            16 => 4,
            _ => return None,
        };
        let side = PAGE_QUADS + 1;
        if first.level != 0
            || !scale.step.is_finite()
            || scale.step <= 0.
            || pages.iter().any(|p| p.heights.len() != side * side)
        {
            return None;
        }
        let per_sector =
            (astra_engine_client::world::SECTOR_SIZE / (SPACING * PAGE_QUADS as f32)) as i64;
        let sector = |a: i64| {
            i32::try_from(a.checked_add(n as i64 - 1)?.div_euclid(per_sector)).ok()?;
            i32::try_from(a.div_euclid(per_sector)).ok()
        };
        let base = Sector::new(sector(first.x)?, sector(first.z)?);
        let origin = Position::new(base, first.corner_from(base));
        for (i, p) in pages.iter().enumerate() {
            let left = i % n != 0;
            let above = i >= n;
            for j in 0..side {
                if (left && p.heights[j * side] != pages[i - 1].heights[j * side + PAGE_QUADS])
                    || (above && p.heights[j] != pages[i - n].heights[side * PAGE_QUADS + j])
                {
                    return None;
                }
            }
        }
        let field = HeightField::new((n * PAGE_QUADS + 1) as u32, SPACING, |x, z| {
            let (x, z) = (x as usize, z as usize);
            let px = (x / PAGE_QUADS).min(n - 1);
            let pz = (z / PAGE_QUADS).min(n - 1);
            let at = (z - pz * PAGE_QUADS) * side + x - px * PAGE_QUADS;
            Some(scale.metres(pages[pz * n + px].heights[at]))
        })?;
        Some(Self {
            origin,
            field,
            version,
        })
    }
}
