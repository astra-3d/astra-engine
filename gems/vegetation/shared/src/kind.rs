//! What a kind of plant is like, and where it likes to stand.

use serde::{Deserialize, Serialize};

/// A kind of plant, or of rocks, or of anything else that stands around in large numbers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlantKind {
    /// Its number in the files. No two kinds of a garden have the same one.
    pub id: u8,
    /// What people call it.
    pub name: String,
    /// The files of its models in the project. Each plant has one of them.
    pub models: Vec<String>,
    /// How many there are on 100 m² where it is dense.
    pub density: f32,
    /// No two are closer than this, in metres.
    pub gap: f32,
    /// The smallest and the largest, where 1 is as large as the model.
    pub size: [f32; 2],
    /// Whether each one looks another way.
    pub turns: bool,
    /// How far they lean at most, in degrees.
    pub lean: f32,
    /// 0 stands upright, and 1 stands straight on the slope.
    pub align: f32,
    /// How deep they are in the ground, in metres.
    pub sink: f32,
    /// The ground that they like, in degrees. 0 is level.
    pub slope: [f32; 2],
    /// The heights that they like, in metres.
    pub height: [f32; 2],
    /// The ground layers that they like, by their numbers. None means that all are fine.
    pub layers: Vec<u8>,
    /// How much of the ground is left free between groups of them, from 0 to 1.
    pub clumps: f32,
    /// How large such groups are, in metres.
    pub clump_size: f32,
    /// Whether they grow by themselves wherever they like it.
    pub grows: bool,
    /// How far away they can be seen, in metres.
    pub reach: f32,
    /// How thick the trunk is that nobody can walk through, as its radius in metres. 0 for none.
    pub solid: f32,
    /// How high that is, in metres.
    pub tall: f32,
}

impl Default for PlantKind {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            models: Vec::new(),
            density: 10.0,
            gap: 0.5,
            size: [0.8, 1.2],
            turns: true,
            lean: 4.0,
            align: 0.3,
            sink: 0.0,
            slope: [0.0, 40.0],
            height: [-12_000.0, 12_000.0],
            layers: Vec::new(),
            clumps: 0.0,
            clump_size: 25.0,
            grows: false,
            reach: 300.0,
            solid: 0.0,
            tall: 3.0,
        }
    }
}

impl PlantKind {
    /// The most of them on 100 m² that can be asked for.
    pub const DENSEST: f32 = 4000.0;

    /// The length of the cells that it is loaded in, as a power of two times 32 m, for
    /// [`CellId::size`](crate::CellId::size). They are short for what is only seen from close by.
    pub fn cell_size(&self) -> u8 {
        (0..3_u8)
            .rev()
            .find(|size| (64 << size) as f32 <= self.reach)
            .map_or(0, |size| size + 1)
            .min(3)
    }

    /// Values from a file or a person, so that nothing in here can go on for ever.
    pub(crate) fn sound(mut self) -> Self {
        let finite = |value: &mut f32, low: f32, high: f32, usual: f32| {
            *value = if value.is_finite() { *value } else { usual }.clamp(low, high);
        };
        let usual = Self::default();
        finite(&mut self.density, 0.0, Self::DENSEST, usual.density);
        finite(&mut self.gap, 0.0, 1000.0, usual.gap);
        finite(&mut self.size[0], 0.01, 100.0, 1.0);
        finite(&mut self.size[1], 0.01, 100.0, 1.0);
        finite(&mut self.lean, 0.0, 90.0, 0.0);
        finite(&mut self.align, 0.0, 1.0, 0.0);
        finite(&mut self.sink, -100.0, 100.0, 0.0);
        finite(&mut self.slope[0], 0.0, 90.0, 0.0);
        finite(&mut self.slope[1], 0.0, 90.0, 90.0);
        finite(&mut self.height[0], -1e5, 1e5, -1e5);
        finite(&mut self.height[1], -1e5, 1e5, 1e5);
        finite(&mut self.clumps, 0.0, 1.0, 0.0);
        finite(&mut self.clump_size, 1.0, 1e4, usual.clump_size);
        // Grass on every square metre up to the horizon would fill any memory.
        let far = (2e6 / self.density.max(0.01)).sqrt() * 10.0;
        finite(&mut self.reach, 10.0, far.clamp(10.0, 8000.0), usual.reach);
        finite(&mut self.solid, 0.0, 50.0, 0.0);
        finite(&mut self.tall, 0.1, 200.0, usual.tall);
        self
    }
}
