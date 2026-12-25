//! Shaping and painting land.

use std::collections::{HashMap, HashSet, VecDeque};
use std::io::Result;
use std::sync::Arc;

use astra_engine::prelude::*;
use astra_engine::world::SECTOR_SIZE;

use crate::files::MOST_SECTORS;
use crate::finer::REACH;
use crate::lay::Only;
use crate::page::{HOLE, mean, mean_normal, slope_normal};
use crate::{Area, LAYERS, LEVELS, Land, PAGE_QUADS, Page, PageId, SPACING, WEIGHT_QUADS};

/// So many strokes can be taken back.
const STEPS: usize = 100;

/// How a brush gets weaker towards its edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Falloff {
    /// Soft at both ends.
    #[default]
    Smooth,
    /// Straight, as a cone.
    Straight,
    /// Round on top, as a ball.
    Round,
    /// Sharp in the middle.
    Sharp,
}

/// Where and how much something is changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LandBrush {
    /// In metres.
    pub radius: f32,
    /// The part of the radius in which it gets weaker, from 0 to 1.
    pub soft: f32,
    /// How it gets weaker there.
    pub falloff: Falloff,
    /// How much one touch does, from 0 to 1.
    pub strength: f32,
    /// A square along the axes, and not a circle.
    pub is_square: bool,
    /// Only this ground is changed. None means all of it.
    pub only: Option<Only>,
}

impl Default for LandBrush {
    fn default() -> Self {
        Self {
            radius: 30.0,
            soft: 0.5,
            falloff: Falloff::Smooth,
            strength: 0.3,
            is_square: false,
            only: None,
        }
    }
}

impl LandBrush {
    /// How far a place is from its middle, where 1 is its edge.
    fn far(&self, [x, z]: [f32; 2]) -> f32 {
        let far = if self.is_square {
            x.abs().max(z.abs())
        } else {
            x.hypot(z)
        };
        far / self.radius.max(1e-3)
    }

    /// How strong it is at a place so far from its middle, in metres.
    fn at(&self, away: [f32; 2]) -> f32 {
        self.fade(self.far(away)) * self.strength
    }

    /// Its middle on the grid of level 0, and the places that it reaches. None if it has no size.
    pub(crate) fn area(&self, at: Position) -> Option<([f64; 2], [[i64; 2]; 2])> {
        if !(self.radius > 0.0 && self.radius.is_finite() && at.local.is_finite()) {
            return None;
        }
        let middle = grid(at);
        let reach = f64::from(self.radius / SPACING);
        let area = [
            middle.map(|v| (v - reach).ceil() as i64),
            middle.map(|v| (v + reach).floor() as i64),
        ];
        (area[0][0] <= area[1][0] && area[0][1] <= area[1][1]).then_some((middle, area))
    }

    /// How strong it is at a place of the grid, on ground with these heights.
    pub(crate) fn on(&self, heights: &Window<f32>, middle: [f64; 2], place: [i64; 2]) -> f32 {
        let far = |i: usize| ((place[i] as f64 - middle[i]) * f64::from(SPACING)) as f32;
        let part = self.at([far(0), far(1)]);
        match &self.only {
            Some(only) if part > 0.0 => part * only.part(heights, place),
            _ => part,
        }
    }

    /// From 1 in the middle to 0 at the edge, which is at 1.
    pub(crate) fn fade(&self, far: f32) -> f32 {
        if far >= 1.0 {
            return 0.0;
        }
        let soft = self.soft.clamp(0.0, 1.0);
        let left = ((1.0 - far) / soft.max(1e-6)).min(1.0);
        match self.falloff {
            Falloff::Smooth => left * left * (3.0 - 2.0 * left),
            Falloff::Straight => left,
            Falloff::Round => (1.0 - (1.0 - left) * (1.0 - left)).sqrt(),
            Falloff::Sharp => 1.0 - (1.0 - left * left).sqrt(),
        }
    }
}

/// Which places [`Tool::Flatten`] changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Flattens {
    /// All of them.
    #[default]
    Both,
    /// Only those that are too low.
    Low,
    /// Only those that are too high.
    High,
}

/// What a touch of the brush does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tool {
    /// Lifts the ground by so many metres at full strength, or lowers it.
    Raise(f32),
    /// Makes it more even.
    Smooth,
    /// Brings it to a height in metres.
    Flatten {
        /// The height in metres.
        to: f32,
        /// What is changed.
        which: Flattens,
    },
    /// Cuts it into steps of a height in metres.
    Steps(f32),
    /// Lifts and lowers it without order.
    Noise {
        /// How far apart hills are, in metres.
        size: f32,
        /// How high they get at full strength, in metres.
        height: f32,
        /// Another number gives other hills.
        seed: u32,
    },
    /// Lets loose ground slide down where it is steeper than this: the height over the length.
    Slide(f32),
    /// Lets so many drops of rain run down, which carry ground along.
    Rain {
        /// For each 100 m².
        drops: f32,
        /// Another number gives other drops.
        seed: u32,
    },
    /// Brings it back to the height of land that nobody has touched.
    Erase,
    /// Puts more of one of the [`LAYERS`] there, by its number.
    Paint(usize),
    /// Makes a hole into the ground, such as for a cave.
    Dig,
    /// Closes holes.
    Fill,
}

/// All sectors, and the pages above them.
type Sectors = Arc<HashSet<PageId>>;

/// One stroke, as pages before and after it.
#[derive(Clone, Debug, Default)]
struct Step {
    pages: HashMap<PageId, [Arc<Page>; 2]>,
    /// If some have come or gone.
    sectors: Option<[Sectors; 2]>,
}

/// Changes [`Land`], stroke by stroke, and takes strokes back. All copies of the land show the
/// changes at once. [`Land::save`] writes them into the files.
#[derive(Debug)]
pub struct Sculptor {
    land: Land,
    /// Pages of level 0 as they are in this stroke, finer than the files hold them. Without that,
    /// weak touches would be lost.
    heights: HashMap<PageId, Vec<f32>>,
    weights: HashMap<PageId, Vec<[f32; LAYERS.len()]>>,
    now: Step,
    past: VecDeque<Step>,
    future: Vec<Step>,
}

/// Values in a rectangle of the grid of a level. Places without land have none.
pub(crate) struct Window<T> {
    first: [i64; 2],
    pub size: [usize; 2],
    pub values: Vec<Option<T>>,
}

impl<T: Copy> Window<T> {
    /// From the first to the last place, with both.
    fn new(first: [i64; 2], last: [i64; 2]) -> Self {
        let size = [0, 1].map(|i| (last[i] - first[i] + 1).max(0) as usize);
        Self {
            first,
            size,
            values: vec![None; size[0] * size[1]],
        }
    }

    pub fn get(&self, x: i64, z: i64) -> Option<T> {
        let [x, z] = [x - self.first[0], z - self.first[1]].map(usize::try_from);
        let (Ok(x), Ok(z)) = (x, z) else { return None };
        let is_in = x < self.size[0] && z < self.size[1];
        is_in.then(|| self.values[z * self.size[0] + x]).flatten()
    }

    /// The place of a value.
    pub fn place(&self, i: usize) -> [i64; 2] {
        let wide = self.size[0];
        [
            self.first[0] + (i % wide) as i64,
            self.first[1] + (i / wide) as i64,
        ]
    }

    /// Every page with places in it: how its rows and those of the window lie on each other.
    fn pages(&self, level: u8, quads: usize) -> Vec<(PageId, Vec<Row>)> {
        let quads = quads as i64;
        let last = [0, 1].map(|i| self.first[i] + self.size[i] as i64 - 1);
        // Both pages at an edge have what is on it.
        let span = |i: usize| -> Vec<i64> {
            let low = (self.first[i] - 1).div_euclid(quads);
            (low..=last[i].div_euclid(quads)).collect()
        };
        let (across, down) = (span(0), span(1));
        let places = down
            .iter()
            .flat_map(|z| across.iter().map(move |x| (*x, *z)));
        places
            .filter_map(|(x, z)| {
                let corner = [x * quads, z * quads];
                let from = [0, 1].map(|i| self.first[i].max(corner[i]));
                let to = [0, 1].map(|i| last[i].min(corner[i] + quads));
                if from[0] > to[0] || from[1] > to[1] {
                    return None;
                }
                let count = (to[0] - from[0] + 1) as usize;
                let rows = (from[1]..=to[1]).map(|row| Row {
                    page: ((row - corner[1]) * (quads + 1) + from[0] - corner[0]) as usize,
                    window: (row - self.first[1]) as usize * self.size[0]
                        + (from[0] - self.first[0]) as usize,
                    count,
                });
                Some((PageId { level, x, z }, rows.collect()))
            })
            .collect()
    }
}

/// The pages of a level with places in an area.
fn pages_with(area: [[i64; 2]; 2], level: u8, quads: usize) -> impl Iterator<Item = PageId> {
    let quads = quads as i64;
    let span = move |i: usize| (area[0][i] - 1).div_euclid(quads)..=area[1][i].div_euclid(quads);
    span(1).flat_map(move |z| span(0).map(move |x| PageId { level, x, z }))
}

/// So many values that follow each other in a page and in a window.
struct Row {
    page: usize,
    window: usize,
    count: usize,
}

/// The values of a page of one sort. Weights are in two halves, so `which` says the half.
trait Sort: Copy {
    const QUADS: usize;
    fn of(page: &Page, which: usize) -> &[Self];
    fn of_mut(page: &mut Page, which: usize) -> &mut [Self];
}

impl Sort for u16 {
    const QUADS: usize = PAGE_QUADS;
    fn of(page: &Page, _: usize) -> &[Self] {
        &page.heights
    }
    fn of_mut(page: &mut Page, _: usize) -> &mut [Self] {
        &mut page.heights
    }
}

impl Sort for [i8; 2] {
    const QUADS: usize = PAGE_QUADS;
    fn of(page: &Page, _: usize) -> &[Self] {
        &page.normals
    }
    fn of_mut(page: &mut Page, _: usize) -> &mut [Self] {
        &mut page.normals
    }
}

impl Sort for [u8; 4] {
    const QUADS: usize = WEIGHT_QUADS;
    fn of(page: &Page, which: usize) -> &[Self] {
        &page.weights[which]
    }
    fn of_mut(page: &mut Page, which: usize) -> &mut [Self] {
        &mut page.weights[which]
    }
}

/// Pages that are changed together.
struct Work {
    land: Land,
    pages: HashMap<PageId, Option<Page>>,
    before: HashMap<PageId, Arc<Page>>,
    /// Pages that get files although they are the same. Until now they were made from coarse ones
    /// that are changing.
    kept: HashSet<PageId>,
}

impl Work {
    fn new(land: &Land) -> Self {
        Self {
            land: land.clone(),
            pages: HashMap::new(),
            before: HashMap::new(),
            kept: HashSet::new(),
        }
    }

    /// Keeps pages without a file as they are, before what they are made from changes at these
    /// places of level 0.
    fn keep(&mut self, [mut first, mut last]: [[i64; 2]; 2], quads: usize) -> Result<()> {
        for level in 1..LEVELS {
            first = first.map(|v| (v - 1).div_euclid(2));
            last = last.map(|v| (v + 1).div_euclid(2) + 1);
            let reach = REACH * 2;
            let area = [first.map(|v| v * 2 - reach), last.map(|v| v * 2 + reach)];
            for id in pages_with(area, level - 1, quads) {
                if !self.kept.contains(&id) && self.land.contains(id) && !self.land.has_file(id)? {
                    self.load(id)?;
                    self.kept.insert(id);
                }
            }
        }
        Ok(())
    }

    fn load(&mut self, id: PageId) -> Result<Option<&mut Page>> {
        if !self.pages.contains_key(&id) {
            let page = self.land.find(id)?;
            if let Some(page) = &page {
                self.before.insert(id, Arc::new(page.clone()));
            }
            self.pages.insert(id, page);
        }
        Ok(self.pages.get_mut(&id).and_then(Option::as_mut))
    }

    fn gather<T: Sort>(
        &mut self,
        level: u8,
        which: usize,
        [first, last]: [[i64; 2]; 2],
    ) -> Result<Window<T>> {
        let mut window = Window::new(first, last);
        for (id, rows) in window.pages(level, T::QUADS) {
            let Some(page) = self.load(id)? else { continue };
            let from = T::of(page, which);
            for row in rows {
                let to = &mut window.values[row.window..row.window + row.count];
                for (to, from) in to.iter_mut().zip(&from[row.page..]) {
                    *to = Some(*from);
                }
            }
        }
        Ok(window)
    }

    fn scatter<T: Sort>(&mut self, level: u8, which: usize, window: &Window<T>) -> Result<()> {
        for (id, rows) in window.pages(level, T::QUADS) {
            let Some(page) = self.load(id)? else { continue };
            let to = T::of_mut(page, which);
            for row in rows {
                let from = &window.values[row.window..row.window + row.count];
                for (to, from) in to[row.page..].iter_mut().zip(from) {
                    if let Some(from) = from {
                        *to = *from;
                    }
                }
            }
        }
        Ok(())
    }

    /// Brings the coarser pages up to date, after places from `first` to `last` have changed.
    /// `pick` makes a value from those around it, `reach` places far.
    fn climb<T: Sort>(
        &mut self,
        which: usize,
        [mut first, mut last]: [[i64; 2]; 2],
        reach: i64,
        pick: impl Fn(&dyn Fn(isize, isize) -> Option<T>) -> T,
    ) -> Result<()> {
        for level in 1..LEVELS {
            let around = [first.map(|v| v - reach), last.map(|v| v + reach)];
            // Places of this level that look at something that has changed.
            first = around[0].map(|v| (v + 1).div_euclid(2));
            last = around[1].map(|v| v.div_euclid(2));
            let wide = [first.map(|v| v * 2 - reach), last.map(|v| v * 2 + reach)];
            let below: Window<T> = self.gather(level - 1, which, wide)?;
            let mut window = Window::new(first, last);
            for i in 0..window.values.len() {
                let [x, z] = window.place(i).map(|v| v * 2);
                let at = |dx: isize, dz: isize| below.get(x + dx as i64, z + dz as i64);
                window.values[i] = at(0, 0).map(|_| pick(&at));
            }
            self.scatter(level, which, &window)?;
        }
        Ok(())
    }
}

/// Numbers without order, the same on every computer.
fn dice(x: i64, z: i64, seed: u32) -> f32 {
    let mut n = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(seed) << 32;
    n = (n ^ z as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    n = (n ^ (n >> 29)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((n ^ (n >> 32)) as u32 >> 8) as f32 / 16_777_216.0
}

/// Hills from -1 to 1, with smaller ones on them.
fn hills(x: f64, z: f64, seed: u32) -> f32 {
    let one = |x: f64, z: f64, seed| {
        let (left, top) = (x.floor(), z.floor());
        let ease = |t: f64| (t * t * t * (t * (t * 6.0 - 15.0) + 10.0)) as f32;
        let (across, down) = (ease(x - left), ease(z - top));
        let (left, top) = (left as i64, top as i64);
        let row = |z| dice(left, z, seed) * (1.0 - across) + dice(left + 1, z, seed) * across;
        (row(top) * (1.0 - down) + row(top + 1) * down) * 2.0 - 1.0
    };
    let mut sum = 0.0;
    let (mut size, mut strength) = (1.0, 0.5);
    for i in 0..5 {
        sum += one(x * size, z * size, seed.wrapping_add(i * 7919)) * strength;
        size *= 2.03;
        strength *= 0.5;
    }
    sum
}

/// Places of the grid of level 0, counted from the sector at the origin.
pub(crate) fn grid(at: Position) -> [f64; 2] {
    let along = |sector: i32, local: f32| {
        let side = f64::from(SECTOR_SIZE);
        (f64::from(sector) * side + f64::from(local) + side / 2.0) / f64::from(SPACING)
    };
    [
        along(at.sector.x, at.local.x),
        along(at.sector.z, at.local.z),
    ]
}

/// The place in the world of one on the grid.
pub(crate) fn place(at: [f64; 2]) -> Position {
    let side = f64::from(SECTOR_SIZE);
    let [x, z] = at.map(|v| {
        let v = v * f64::from(SPACING);
        let sector = (v / side).floor();
        (sector as i32, (v - (sector + 0.5) * side) as f32)
    });
    Position::new(Sector::new(x.0, z.0), Vec3::new(x.1, 0.0, z.1))
}

impl Sculptor {
    /// Begins to change land.
    pub fn new(land: Land) -> Self {
        Self {
            land,
            heights: HashMap::new(),
            weights: HashMap::new(),
            now: Step::default(),
            past: VecDeque::new(),
            future: Vec::new(),
        }
    }

    /// What it changes.
    pub fn land(&self) -> &Land {
        &self.land
    }

    /// The height of the ground in metres. None where there is no land.
    ///
    /// # Errors
    ///
    /// If a page cannot be read.
    pub fn height(&self, at: Position) -> Result<Option<f32>> {
        let mut relief = crate::Relief::new(self.land.scale());
        let id = PageId::at(at, 0);
        Ok(self.land.find(id)?.and_then(|page| {
            relief.insert(id, &page);
            relief.height(at)
        }))
    }

    /// Touches the land with a brush. Touches until [`finish`](Self::finish) are one stroke.
    ///
    /// # Errors
    ///
    /// If a page cannot be read. Nothing has changed then.
    pub fn touch(&mut self, at: Position, brush: &LandBrush, tool: Tool) -> Result<()> {
        let Some((middle, area)) = brush.area(at) else {
            return Ok(());
        };
        if let Tool::Paint(layer) = tool {
            return self.paint(middle, brush, layer.min(LAYERS.len() - 1));
        }
        let away = move |[x, z]: [i64; 2]| {
            let far = |i: usize, v: i64| ((v as f64 - middle[i]) * f64::from(SPACING)) as f32;
            [far(0, x), far(1, z)]
        };
        if matches!(tool, Tool::Dig | Tool::Fill) {
            return self.dig(
                area,
                |place| brush.far(away(place)) < 1.0,
                tool == Tool::Dig,
            );
        }
        let empty = self.land.scale().empty;
        self.shape(area, |old| {
            let mut new = old.values.clone();
            let strength = |place| brush.on(old, middle, place);
            match tool {
                Tool::Slide(steep) => slide(old, &mut new, steep, strength),
                Tool::Rain { drops, seed } => rain(old, &mut new, drops, seed, strength),
                _ => {
                    for (i, new) in new.iter_mut().enumerate() {
                        let Some(height) = new else { continue };
                        let place = old.place(i);
                        let part = strength(place);
                        if part <= 0.0 {
                            continue;
                        }
                        *height += part * step(tool, old, place, *height, empty);
                    }
                }
            }
            new
        })
    }

    /// Makes a way from one place to another that goes up evenly. `width` is in metres, and `soft`
    /// is the part of it that goes over into the land beside it, from 0 to 1.
    ///
    /// # Errors
    ///
    /// If a page cannot be read. Nothing has changed then.
    pub fn ramp(&mut self, from: Position, to: Position, width: f32, soft: f32) -> Result<()> {
        let (a, b) = (grid(from), grid(to));
        let way = [b[0] - a[0], b[1] - a[1]];
        let long = way[0] * way[0] + way[1] * way[1];
        let has_size = long > 0.0 && long.is_finite() && width > 0.0 && width.is_finite();
        if !has_size {
            return Ok(());
        }
        let (low, high) = (from.local.y, to.local.y);
        let brush = LandBrush {
            radius: width / 2.0,
            soft,
            strength: 1.0,
            ..LandBrush::default()
        };
        let reach = f64::from(brush.radius / SPACING);
        let area = [
            [0, 1].map(|i| (a[i].min(b[i]) - reach).ceil() as i64),
            [0, 1].map(|i| (a[i].max(b[i]) + reach).floor() as i64),
        ];
        self.shape(area, |old| {
            let mut new = old.values.clone();
            for (i, new) in new.iter_mut().enumerate() {
                let Some(height) = new else { continue };
                let [x, z] = old.place(i).map(|v| v as f64);
                let [x, z] = [x - a[0], z - a[1]];
                let along = ((x * way[0] + z * way[1]) / long).clamp(0.0, 1.0);
                let far = (x - way[0] * along).hypot(z - way[1] * along) as f32 * SPACING;
                let goal = low + (high - low) * along as f32;
                *height += (goal - *height) * brush.fade(far / brush.radius);
            }
            new
        })
    }

    /// The heights in metres as they are in this stroke.
    pub(crate) fn heights(&self, area: [[i64; 2]; 2]) -> Result<Window<f32>> {
        self.gather(&mut Work::new(&self.land), area)
    }

    fn gather(&self, work: &mut Work, area: [[i64; 2]; 2]) -> Result<Window<f32>> {
        let scale = self.land.scale();
        let numbers = work.gather::<u16>(0, 0, area)?;
        let mut all = Window {
            first: numbers.first,
            size: numbers.size,
            values: (numbers.values.iter())
                .map(|n| n.map(|n| scale.metres(n)))
                .collect(),
        };
        for (id, rows) in all.pages(0, PAGE_QUADS) {
            let Some(fine) = self.heights.get(&id) else {
                continue;
            };
            for row in rows {
                let to = &mut all.values[row.window..row.window + row.count];
                for (to, from) in to.iter_mut().zip(&fine[row.page..]) {
                    *to = Some(*from);
                }
            }
        }
        Ok(all)
    }

    /// Changes heights. `area` is from the first to the last place that can change.
    pub(crate) fn shape(
        &mut self,
        area: [[i64; 2]; 2],
        change: impl FnOnce(&Window<f32>) -> Vec<Option<f32>>,
    ) -> Result<()> {
        // Those beside it are needed for slopes, and once more for normals.
        let wide = [area[0].map(|v| v - 2), area[1].map(|v| v + 2)];
        let scale = self.land.scale();
        let mut work = Work::new(&self.land);
        let old = self.gather(&mut work, wide)?;
        let highest = scale.metres(u16::MAX);
        let mut new = change(&old);
        for (i, new) in new.iter_mut().enumerate() {
            let place = old.place(i);
            let is_in = (0..2).all(|i| (area[0][i]..=area[1][i]).contains(&place[i]));
            if !is_in {
                *new = old.values[i];
            } else if let Some(new) = new {
                *new = new.clamp(scale.floor, highest);
            }
        }
        let new = Window { values: new, ..old };

        let numbers = Window {
            first: new.first,
            size: new.size,
            values: (new.values.iter())
                .map(|h| h.map(|h| scale.number(h)))
                .collect(),
        };
        work.scatter(0, 0, &numbers)?;
        // Slopes look one place further than what has changed.
        let around = [area[0].map(|v| v - 1), area[1].map(|v| v + 1)];
        let mut normals = work.gather::<[i8; 2]>(0, 0, around)?;
        for i in 0..normals.values.len() {
            let [x, z] = normals.place(i);
            if normals.values[i].is_none_or(|n| n == HOLE) {
                continue;
            }
            normals.values[i] = normal(&new, x, z);
        }
        work.scatter(0, 0, &normals)?;
        work.climb::<u16>(0, area, 0, |at| {
            at(0, 0).expect("asked only where there is one")
        })?;
        work.climb(0, around, 1, mean_normal)?;
        work.keep(around, PAGE_QUADS)?;

        let mut fine = Vec::new();
        for (id, rows) in new.pages(0, PAGE_QUADS) {
            if let Some(Some(page)) = work.pages.get(&id) {
                let start = || page.heights.iter().map(|n| scale.metres(*n)).collect();
                fine.push((id, rows, start()));
            }
        }
        self.publish(work);
        for (id, rows, start) in fine {
            let page: &mut Vec<f32> = self.heights.entry(id).or_insert(start);
            for row in rows {
                let from = &new.values[row.window..row.window + row.count];
                for (to, from) in page[row.page..].iter_mut().zip(from) {
                    if let Some(from) = from {
                        *to = *from;
                    }
                }
            }
        }
        Ok(())
    }

    fn paint(&mut self, middle: [f64; 2], brush: &LandBrush, layer: usize) -> Result<()> {
        let spacing = f64::from(SPACING) * (PAGE_QUADS / WEIGHT_QUADS) as f64;
        let middle = middle.map(|v| v * f64::from(SPACING) / spacing);
        let reach = f64::from(brush.radius) / spacing;
        let area = [
            middle.map(|v| (v - reach).ceil() as i64),
            middle.map(|v| (v + reach).floor() as i64),
        ];
        if area[0][0] > area[1][0] || area[0][1] > area[1][1] {
            return Ok(());
        }
        // The ground itself has a finer grid.
        let times = (PAGE_QUADS / WEIGHT_QUADS) as i64;
        let heights = match &brush.only {
            Some(_) => {
                let wide = [
                    area[0].map(|v| v * times - 1),
                    area[1].map(|v| v * times + 1),
                ];
                Some(self.heights(wide)?)
            }
            None => None,
        };
        self.cover(area, layer, |place| {
            let far = |i: usize| ((place[i] as f64 - middle[i]) * spacing) as f32;
            let part = brush.at([far(0), far(1)]).clamp(0.0, 1.0);
            match (&brush.only, &heights) {
                (Some(only), Some(heights)) if part > 0.0 => {
                    part * only.part(heights, place.map(|v| v * times))
                }
                _ => part,
            }
        })
    }

    /// Paints a layer. `area` is from the first to the last place of the grid of weights, and
    /// `part` says how much of the way to it each of them goes.
    pub(crate) fn cover(
        &mut self,
        area: [[i64; 2]; 2],
        layer: usize,
        part: impl Fn([i64; 2]) -> f32,
    ) -> Result<()> {
        let mut work = Work::new(&self.land);
        let first = work.gather::<[u8; 4]>(0, 0, area)?;
        let second = work.gather::<[u8; 4]>(0, 1, area)?;
        let mut all = Window::<[f32; 8]>::new(area[0], area[1]);
        for (all, pair) in (all.values.iter_mut()).zip(first.values.iter().zip(&second.values)) {
            let (Some(a), Some(b)) = pair else { continue };
            *all = Some([a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]].map(f32::from));
        }
        for (id, rows) in all.pages(0, WEIGHT_QUADS) {
            let Some(fine) = self.weights.get(&id) else {
                continue;
            };
            for row in rows {
                let to = &mut all.values[row.window..row.window + row.count];
                for (to, from) in to.iter_mut().zip(&fine[row.page..]) {
                    *to = Some(*from);
                }
            }
        }
        let mut halves = [first, second];
        for i in 0..all.values.len() {
            let part = part(all.place(i));
            let Some(weights) = &mut all.values[i] else {
                continue;
            };
            for (i, weight) in weights.iter_mut().enumerate() {
                let goal = if i == layer { 255.0 } else { 0.0 };
                *weight += (goal - *weight) * part;
            }
            for (half, weights) in halves.iter_mut().zip(weights.as_chunks::<4>().0) {
                half.values[i] = Some(weights.map(|w| w.round() as u8));
            }
        }
        for (i, half) in halves.iter().enumerate() {
            work.scatter(0, i, half)?;
            work.climb::<[u8; 4]>(i, area, 1, mean)?;
        }
        work.keep(area, WEIGHT_QUADS)?;
        let mut fine = Vec::new();
        for (id, rows) in all.pages(0, WEIGHT_QUADS) {
            if let Some(Some(page)) = work.pages.get(&id) {
                let pairs = page.weights[0].iter().zip(&page.weights[1]);
                let start = pairs
                    .map(|(a, b)| [a[0], a[1], a[2], a[3], b[0], b[1], b[2], b[3]].map(f32::from));
                fine.push((id, rows, start.collect()));
            }
        }
        self.publish(work);
        for (id, rows, start) in fine {
            let page: &mut Vec<[f32; 8]> = self.weights.entry(id).or_insert(start);
            for row in rows {
                let from = &all.values[row.window..row.window + row.count];
                for (to, from) in page[row.page..].iter_mut().zip(from) {
                    if let Some(from) = from {
                        *to = *from;
                    }
                }
            }
        }
        Ok(())
    }

    fn dig(
        &mut self,
        area: [[i64; 2]; 2],
        is_in: impl Fn([i64; 2]) -> bool,
        is_hole: bool,
    ) -> Result<()> {
        let scale = self.land.scale();
        let mut work = Work::new(&self.land);
        let around = [area[0].map(|v| v - 1), area[1].map(|v| v + 1)];
        let numbers = work.gather::<u16>(0, 0, around)?;
        let heights = Window {
            first: numbers.first,
            size: numbers.size,
            values: (numbers.values.iter())
                .map(|n| n.map(|n| scale.metres(n)))
                .collect(),
        };
        let mut normals = work.gather::<[i8; 2]>(0, 0, area)?;
        for i in 0..normals.values.len() {
            let place = normals.place(i);
            if normals.values[i].is_none() || !is_in(place) {
                continue;
            }
            if is_hole {
                normals.values[i] = Some(HOLE);
            } else if normals.values[i] == Some(HOLE) {
                normals.values[i] = normal(&heights, place[0], place[1]);
            }
        }
        work.scatter(0, 0, &normals)?;
        work.climb(0, area, 1, mean_normal)?;
        work.keep(area, PAGE_QUADS)?;
        self.publish(work);
        Ok(())
    }

    fn set_sectors(&mut self, new: HashSet<PageId>) {
        let old = self.land.edits().sectors();
        let new = Arc::new(new);
        self.land.set_sectors(Arc::clone(&new));
        match &mut self.now.sectors {
            Some(pair) => pair[1] = new,
            none => *none = Some([old, new]),
        }
    }

    /// Adds level land where there is none. Returns whether there was room for it: land has at
    /// most 10 million sectors.
    pub fn add_sectors(&mut self, area: Area) -> bool {
        let count = area.size.map(|v| v as usize);
        let count = count[0].saturating_mul(count[1]);
        if count.saturating_add(self.land.sectors()) > MOST_SECTORS {
            return false;
        }
        let mut all = HashSet::clone(&self.land.edits().sectors());
        let before = all.len();
        crate::files::add(&mut all, area.sectors());
        if all.len() > before {
            self.set_sectors(all);
        }
        true
    }

    /// Takes a sector away, with everything on it. The last one stays.
    ///
    /// # Errors
    ///
    /// If a page cannot be read. The sector is still there then.
    pub fn remove_sector(&mut self, sector: Sector) -> Result<()> {
        let id = PageId::of_sector(sector);
        if !self.land.contains(id) || self.land.sectors() < 2 {
            return Ok(());
        }
        // Coarse pages reach further than a sector, so its hills have to go from them too. What
        // is on its edges belongs to its neighbours.
        let side = (PAGE_QUADS as i64) << id.level;
        let first = [id.x, id.z].map(|v| v * side);
        let empty = self.land.scale().empty;
        for (x, z) in (0..4)
            .flat_map(|z| (0..4).map(move |x| [x, z]))
            .map(|[x, z]| (x, z))
        {
            let quarter = side / 4;
            let low = [first[0] + x * quarter, first[1] + z * quarter];
            let area = [
                [0, 1].map(|i| low[i].max(first[i] + 1)),
                [0, 1].map(|i| (low[i] + quarter - 1).min(first[i] + side - 1)),
            ];
            self.shape(area, |old| {
                old.values.iter().map(|v| v.map(|_| empty)).collect()
            })?;
        }
        let mut all = HashSet::clone(&self.land.edits().sectors());
        let mut gone = Some(id);
        while let Some(page) = gone {
            all.remove(&page);
            // The one above stays if it has others.
            gone = page.parent().filter(|parent| {
                let children = parent.children().into_iter().flatten();
                !children.into_iter().any(|child| all.contains(&child))
            });
        }
        self.set_sectors(all);
        Ok(())
    }

    fn publish(&mut self, work: Work) {
        let Work {
            mut pages,
            before,
            kept,
            ..
        } = work;
        let mut new = Vec::new();
        for (id, old) in before {
            let Some(mut page) = pages.remove(&id).flatten() else {
                continue;
            };
            page.find_range();
            if page == *old && !kept.contains(&id) {
                continue;
            }
            let page = Arc::new(page);
            new.push((id, Arc::clone(&page)));
            self.now
                .pages
                .entry(id)
                .and_modify(|step| step[1] = Arc::clone(&page))
                .or_insert([old, page]);
        }
        if !new.is_empty() {
            self.land.put(new);
        }
    }

    /// Ends a stroke, so that it can be taken back. Returns whether it has changed anything.
    pub fn finish(&mut self) -> bool {
        self.heights.clear();
        self.weights.clear();
        let step = std::mem::take(&mut self.now);
        if step.pages.is_empty() && step.sectors.is_none() {
            return false;
        }
        self.future.clear();
        self.past.push_back(step);
        if self.past.len() > STEPS {
            self.past.pop_front();
        }
        true
    }

    /// Takes the last stroke back, or does it again. Returns whether there was one.
    pub fn step(&mut self, is_back: bool) -> bool {
        self.finish();
        let step = if is_back {
            self.past.pop_back()
        } else {
            self.future.pop()
        };
        let Some(step) = step else { return false };
        // Pages can only be shown where there are sectors.
        if let Some(pair) = &step.sectors {
            self.land
                .set_sectors(Arc::clone(&pair[usize::from(!is_back)]));
        }
        let pages = step.pages.iter().map(|(id, pair)| {
            let page = &pair[usize::from(!is_back)];
            (*id, Arc::clone(page))
        });
        self.land.put(pages);
        if is_back {
            self.future.push(step);
        } else {
            self.past.push_back(step);
        }
        true
    }
}

/// By how much the ground goes up at a place at full strength.
fn step(tool: Tool, old: &Window<f32>, [x, z]: [i64; 2], height: f32, empty: f32) -> f32 {
    match tool {
        Tool::Raise(metres) => metres,
        Tool::Smooth => {
            let mut sum = 0.0;
            let mut count = 0.0;
            for (dx, dz) in (-2..=2_i64).flat_map(|z| (-2..=2_i64).map(move |x| (x, z))) {
                if let Some(height) = old.get(x + dx, z + dz) {
                    let weight = ((3 - dx.abs()) * (3 - dz.abs())) as f32;
                    sum += height * weight;
                    count += weight;
                }
            }
            sum / count - height
        }
        Tool::Flatten { to, which } => match which {
            Flattens::Low if height > to => 0.0,
            Flattens::High if height < to => 0.0,
            _ => to - height,
        },
        Tool::Steps(high) => {
            let high = high.max(0.1);
            let at = height / high;
            let part = at - at.floor();
            // Level for most of it, and then steep.
            let steep = ((part - 0.7) / 0.3).clamp(0.0, 1.0);
            (at.floor() + steep) * high - height
        }
        Tool::Noise { size, height, seed } => {
            let size = f64::from(size.max(1.0) / SPACING);
            hills(x as f64 / size, z as f64 / size, seed) * height
        }
        Tool::Erase => empty - height,
        Tool::Slide(_) | Tool::Rain { .. } | Tool::Paint(_) | Tool::Dig | Tool::Fill => 0.0,
    }
}

/// Moves ground from steep places to those below them, without losing any.
fn slide(
    old: &Window<f32>,
    new: &mut [Option<f32>],
    steep: f32,
    strength: impl Fn([i64; 2]) -> f32,
) {
    const ROUNDS: usize = 4;
    let [wide, high] = old.size;
    let most = steep.max(0.0) * SPACING;
    let mut moved = vec![0.0; new.len()];
    for _ in 0..ROUNDS {
        for z in 1..high.saturating_sub(1) {
            for x in 1..wide.saturating_sub(1) {
                let i = z * wide + x;
                let Some(here) = new[i] else { continue };
                let part = strength(old.place(i));
                if part <= 0.0 {
                    continue;
                }
                let beside = [i - 1, i + 1, i - wide, i + wide];
                let over = beside.map(|n| {
                    // Only where the brush is too, so that the edge does not pile up.
                    let is_in = strength(old.place(n)) > 0.0;
                    new[n].map_or(0.0, |n| here - n - most).max(0.0) * f32::from(is_in)
                });
                let sum: f32 = over.iter().sum();
                if sum <= 0.0 {
                    continue;
                }
                let deepest = over.iter().fold(0.0_f32, |a, b| a.max(*b));
                let goes = deepest * 0.4 * part.min(1.0);
                moved[i] -= goes;
                for (n, over) in beside.into_iter().zip(over) {
                    moved[n] += goes * over / sum;
                }
            }
        }
        for (new, moved) in new.iter_mut().zip(&mut moved) {
            if let Some(new) = new {
                *new += *moved;
            }
            *moved = 0.0;
        }
    }
}

/// Lifts four corners together by so many metres.
fn spread(heights: &mut [Option<f32>], corners: [usize; 4], shares: [f32; 4], metres: f32) {
    for (i, share) in corners.into_iter().zip(shares) {
        if let Some(height) = &mut heights[i] {
            *height += metres * share;
        }
    }
}

/// Lets drops run down. They take ground along where they are fast, and leave it where they are
/// slow.
fn rain(
    old: &Window<f32>,
    new: &mut [Option<f32>],
    drops: f32,
    seed: u32,
    strength: impl Fn([i64; 2]) -> f32,
) {
    const LONGEST: usize = 48;
    let [wide, high] = old.size;
    if wide < 6 || high < 6 {
        return;
    }
    let area = (wide * high) as f32 * SPACING * SPACING;
    let count = (drops.max(0.0) * area / 100.0).min(200_000.0) as i64;
    for drop in 0..count {
        let mut x = 2.0 + dice(drop, 0, seed) * (wide - 5) as f32;
        let mut z = 2.0 + dice(drop, 1, seed) * (high - 5) as f32;
        let (mut way, mut speed, mut water, mut load) = ([0.0_f32; 2], 1.0_f32, 1.0_f32, 0.0_f32);
        for _ in 0..LONGEST {
            let (left, top) = (x as usize, z as usize);
            let i = top * wide + left;
            let corners = [i, i + 1, i + wide, i + wide + 1];
            let [Some(a), Some(b), Some(c), Some(d)] = corners.map(|i| new[i]) else {
                break;
            };
            let (u, v) = (x - left as f32, z - top as f32);
            let shares = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
            let level = |p: [f32; 4]| -> f32 { p.iter().zip(shares).map(|(h, s)| h * s).sum() };
            let here = level([a, b, c, d]);
            let up = [
                (b - a) * (1.0 - v) + (d - c) * v,
                (c - a) * (1.0 - u) + (d - b) * u,
            ];
            way = [0, 1].map(|i| way[i] * 0.3 - up[i] * 0.7);
            let long = way[0].hypot(way[1]);
            if long < 1e-5 {
                break;
            }
            way = way.map(|v| v / long);
            (x, z) = (x + way[0], z + way[1]);
            let is_in = x >= 2.0 && z >= 2.0 && x < (wide - 3) as f32 && z < (high - 3) as f32;
            if !is_in {
                spread(new, corners, shares, load);
                break;
            }
            let part = strength(old.place(i)).min(1.0);
            let next = z as usize * wide + x as usize;
            let falls = here - new[next].unwrap_or(here);
            let room = (falls / SPACING).max(0.01) * speed * water * 1.2;
            if falls < 0.0 || load > room {
                let left = if falls < 0.0 {
                    load.min(-falls)
                } else {
                    (load - room) * 0.3
                };
                load -= left;
                spread(new, corners, shares, left);
            } else {
                let takes = ((room - load) * 0.3).min(falls) * part;
                load += takes;
                spread(new, corners, shares, -takes);
            }
            speed = (speed * speed + falls * 2.0).max(0.0).sqrt().min(8.0);
            water *= 0.96;
        }
    }
}

/// The way out of the ground at a place.
fn normal(heights: &Window<f32>, x: i64, z: i64) -> Option<[i8; 2]> {
    let here = heights.get(x, z)?;
    let at = |dx: i64, dz: i64| heights.get(x + dx, z + dz).unwrap_or(here);
    let slope = |low: f32, high: f32| (low - high) / (2.0 * SPACING);
    Some(slope_normal(
        slope(at(-1, 0), at(1, 0)),
        slope(at(0, -1), at(0, 1)),
    ))
}
