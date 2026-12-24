//! What brushes put on things: snow, dirt, burns, footprints, for the node "Paint".
//!
//! Paint is kept in small blocks of space along the axes of the thing, and only where its surface
//! is. So it works on every model, without coordinates for textures, and goes along with what
//! moves.

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};
use std::path::PathBuf;
use std::sync::Arc;

use astra_engine_client::math::IVec3;
use astra_engine_client::prelude::*;
use astra_engine_client::render::MaterialId;
use astra_engine_client::scene::{AddPart, Holds, PartKind, Property, Shown};

use crate::{Materials, Wears};

/// The key of the part for paint.
pub const PAINT: &str = "paint";

/// Cells along a side of a block.
const SIDE: i32 = 4;
const CELLS: usize = 64;
/// Words before the numbers of the blocks: the size of a cell, the lowest block, how many there
/// are along each axis, and one that is not used.
const HEAD: usize = 8;
/// A brush reaches over so many cells at most, so that nobody waits for a very large one.
const WIDEST: f32 = 96.0;
/// A file cannot have more blocks than this. They have 256 MB.
const MOST: usize = 1 << 20;
/// More places for blocks than this are not on the GPU.
const PLACES: i64 = 1 << 24;
const FILE: &[u8; 8] = b"AEPAINT1";

/// Four numbers from 0 to 255 in each cell, for the four kinds of paint.
type Cells = [[u8; 4]; CELLS];
type Key = [i16; 3];
type Quick = BuildHasherDefault<Mix>;

/// Mixes the six bytes of a [`Key`]. Nobody sends them from outside to make all of them alike.
#[derive(Default)]
struct Mix(u64);

impl Hasher for Mix {
    fn write(&mut self, bytes: &[u8]) {
        for byte in bytes {
            self.0 = self.0 << 8 | u64::from(*byte);
        }
    }

    fn write_usize(&mut self, _: usize) {}

    fn finish(&self) -> u64 {
        self.0.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(26)
    }
}

/// Paint on an entity with a [`MeshInstance`]. Its material sees it with the node "Paint".
#[derive(Component, Clone, Debug, PartialEq)]
pub struct Paint {
    cell: f32,
    blocks: HashMap<Key, Arc<Cells>, Quick>,
    /// The file that it is from.
    file: String,
    /// What is not on the GPU yet.
    touched: HashSet<Key, Quick>,
}

/// How paint is put on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Brush {
    /// In metres.
    pub radius: f32,
    /// How much of it gets weaker towards the edge, from 0 to 1.
    pub soft: f32,
    /// How much of the way to full paint it goes at once, from 0 to 1.
    pub strength: f32,
    /// Which of the four kinds of paint, from 0 to 3.
    pub kind: usize,
    /// Takes paint away.
    pub erases: bool,
}

impl Default for Brush {
    fn default() -> Self {
        Self {
            radius: 0.5,
            soft: 0.5,
            strength: 1.0,
            kind: 0,
            erases: false,
        }
    }
}

impl Default for Paint {
    fn default() -> Self {
        Self::new(0.05)
    }
}

impl Paint {
    /// No paint yet, with cells of so many metres. Finer paint takes more memory: a square metre
    /// has about 100 kB with cells of 5 cm.
    pub fn new(cell: f32) -> Self {
        Self {
            cell: if cell.is_finite() {
                cell.clamp(0.002, 100.0)
            } else {
                0.05
            },
            blocks: HashMap::default(),
            file: String::new(),
            touched: HashSet::default(),
        }
    }

    /// How large a cell is, in metres.
    pub fn cell(&self) -> f32 {
        self.cell
    }

    /// Says which file of the project it is in, so that the part "Paint" does not read it again.
    #[must_use]
    pub fn kept_in(mut self, file: impl Into<String>) -> Self {
        self.file = file.into();
        self
    }

    /// Whether the paint itself is the same.
    pub fn is_same(&self, other: &Self) -> bool {
        self.cell == other.cell && self.blocks == other.blocks
    }

    /// Whether there is no paint at all.
    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Bytes in memory, and the same again on the GPU.
    pub fn size(&self) -> usize {
        self.blocks.len() * size_of::<Cells>()
    }

    fn key(cell: IVec3) -> Option<Key> {
        let block = cell.map(|v| v.div_euclid(SIDE));
        let part = |v: i32| i16::try_from(v).ok();
        Some([part(block.x)?, part(block.y)?, part(block.z)?])
    }

    fn index(cell: IVec3) -> usize {
        let [x, y, z] = cell.map(|v| v.rem_euclid(SIDE)).to_array();
        (x + SIDE * (y + SIDE * z)) as usize
    }

    /// The paint at a place on the thing, in metres along its own axes.
    pub fn at(&self, place: Vec3) -> [f32; 4] {
        let cell = (place / self.cell).floor().as_ivec3();
        let block = Self::key(cell).and_then(|key| self.blocks.get(&key));
        let found = block.map_or([0; 4], |cells| cells[Self::index(cell)]);
        found.map(|v| f32::from(v) / 255.0)
    }

    /// Touches the thing once with a brush. `triangles` is its surface around there; paint is only
    /// kept close to it. Places are in metres along the axes of the thing. Returns whether
    /// anything is different now.
    pub fn dab(&mut self, at: Vec3, brush: &Brush, triangles: &[[Vec3; 3]]) -> bool {
        let radius = brush.radius.clamp(self.cell * 0.5, self.cell * WIDEST);
        if !at.is_finite() || !radius.is_finite() || brush.kind > 3 {
            return false;
        }
        let strength = brush.strength.clamp(0.0, 1.0);
        let soft = brush.soft.clamp(0.001, 1.0);
        const NOTHING: Cells = [[0; 4]; CELLS];
        let mut is_new = false;
        for key in self.near(at, radius, triangles) {
            let old = self.blocks.get(&key);
            // Nothing can be taken away where nothing is.
            if old.is_none() && brush.erases {
                continue;
            }
            let mut cells = old.map_or(NOTHING, |cells| **cells);
            let first = IVec3::from(key.map(i32::from)) * SIDE;
            for (i, cell) in (0..).zip(&mut cells) {
                let way = IVec3::new(i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE);
                let middle = ((first + way).as_vec3() + 0.5) * self.cell;
                let far = middle.distance_squared(at);
                if far >= radius * radius {
                    continue;
                }
                let edge = ((1.0 - far.sqrt() / radius) / soft).min(1.0);
                let part = edge * edge * (3.0 - 2.0 * edge) * strength;
                let now = f32::from(cell[brush.kind]);
                // At least one step, or a weak brush would never get to the end.
                cell[brush.kind] = if brush.erases {
                    (now - now * part) as u8
                } else {
                    (now + (255.0 - now) * part).ceil() as u8
                };
            }
            if old.map_or(NOTHING, |cells| **cells) == cells {
                continue;
            }
            is_new = true;
            self.touched.insert(key);
            if cells == NOTHING {
                self.blocks.remove(&key);
            } else if self.blocks.len() < MOST {
                self.blocks.insert(key, Arc::new(cells));
            }
        }
        is_new
    }

    /// The blocks in a sphere that touch the surface.
    fn near(&self, at: Vec3, radius: f32, triangles: &[[Vec3; 3]]) -> HashSet<Key, Quick> {
        let size = self.cell * SIDE as f32;
        // Between cells, those around are mixed, so one more than what is on the surface.
        let half = size * 0.5 + self.cell;
        let mut found = HashSet::default();
        for [a, b, c] in triangles {
            let (low, high) = (a.min(*b).min(*c), a.max(*b).max(*c));
            let low = low.max(at - radius) - self.cell;
            let high = high.min(at + radius) + self.cell;
            if low.cmpgt(high).any() {
                continue;
            }
            let normal = (b - a).cross(c - a).normalize_or_zero();
            let reach = normal.abs().dot(Vec3::splat(half));
            let [first, last] = [low, high].map(|v| (v / size).floor().as_ivec3());
            for z in first.z..=last.z {
                for y in first.y..=last.y {
                    for x in first.x..=last.x {
                        let block = IVec3::new(x, y, z);
                        let middle = (block.as_vec3() + 0.5) * size;
                        let near = at.clamp(middle - size * 0.5, middle + size * 0.5);
                        if near.distance_squared(at) < radius * radius
                            && (middle - a).dot(normal).abs() <= reach
                            && let Some(key) = Self::key(block * SIDE)
                        {
                            found.insert(key);
                        }
                    }
                }
            }
        }
        found
    }

    /// The bytes for a file.
    pub fn to_bytes(&self) -> Vec<u8> {
        // In order, so that the same paint is the same file.
        let mut keys: Vec<_> = self.blocks.keys().collect();
        keys.sort_unstable();
        let mut bytes = Vec::with_capacity(keys.len() * (6 + 256));
        for key in &keys {
            bytes.extend(key.iter().flat_map(|v| v.to_le_bytes()));
        }
        // Each kind for itself, which gets much smaller.
        for kind in 0..4 {
            for key in &keys {
                bytes.extend(self.blocks[*key].iter().map(|cell| cell[kind]));
            }
        }
        let mut file = FILE.to_vec();
        file.extend(self.cell.to_le_bytes());
        file.extend((keys.len() as u32).to_le_bytes());
        file.extend(miniz_oxide::deflate::compress_to_vec(&bytes, 6));
        file
    }

    /// Reads what [`to_bytes`](Self::to_bytes) has made.
    ///
    /// # Errors
    ///
    /// Fails if it is something else, or damaged.
    pub fn from_bytes(file: &[u8]) -> Result<Self, String> {
        let wrong = || "this is no paint, or it is damaged".to_owned();
        let rest = file.strip_prefix(FILE).ok_or_else(wrong)?;
        let (cell, rest) = rest.split_first_chunk::<4>().ok_or_else(wrong)?;
        let (count, rest) = rest.split_first_chunk::<4>().ok_or_else(wrong)?;
        let cell = f32::from_le_bytes(*cell);
        let count = u32::from_le_bytes(*count) as usize;
        if count > MOST || !(0.002..=100.0).contains(&cell) {
            return Err(wrong());
        }
        let size = count * (6 + CELLS * 4);
        let bytes = miniz_oxide::inflate::decompress_to_vec_with_limit(rest, size);
        let bytes = bytes.ok().filter(|b| b.len() == size).ok_or_else(wrong)?;
        let (keys, cells) = bytes.split_at(count * 6);
        let mut paint = Self::new(cell);
        for (i, key) in keys.as_chunks::<6>().0.iter().enumerate() {
            let part = |at: usize| i16::from_le_bytes([key[at], key[at + 1]]);
            let key = [part(0), part(2), part(4)];
            let mut own = [[0; 4]; CELLS];
            for (kind, all) in cells.chunks_exact(count * CELLS).enumerate() {
                for (cell, v) in own.iter_mut().zip(&all[i * CELLS..]) {
                    cell[kind] = *v;
                }
            }
            paint.blocks.insert(key, Arc::new(own));
        }
        Ok(paint)
    }
}

/// The paint of an entity on the GPU: words of a material that nothing is drawn with.
#[derive(Component, Clone, Debug, PartialEq)]
pub(crate) struct Coated {
    pub material: MaterialId,
    /// The lowest block, and how many there are along each axis.
    low: IVec3,
    count: IVec3,
    /// Where the words of each block begin.
    places: HashMap<Key, u32, Quick>,
    used: usize,
    room: usize,
}

fn words(cells: &Cells) -> [u32; CELLS] {
    cells.map(u32::from_le_bytes)
}

impl Coated {
    fn slot(&self, key: Key) -> Option<usize> {
        let at = IVec3::from(key.map(i32::from)) - self.low;
        let is_in = at.cmpge(IVec3::ZERO).all() && at.cmplt(self.count).all();
        is_in.then(|| (at.x + self.count.x * (at.y + self.count.y * at.z)) as usize)
    }

    /// Everything from the beginning, with some room for more.
    fn fill(&mut self, scene: &mut Scene, paint: &Paint) {
        let keys = paint
            .blocks
            .keys()
            .map(|key| IVec3::from(key.map(i32::from)));
        let (mut low, mut high) = (IVec3::MAX, IVec3::MIN);
        for key in keys {
            (low, high) = (low.min(key), high.max(key));
        }
        if paint.blocks.is_empty() {
            (low, high) = (IVec3::ZERO, IVec3::ZERO);
        }
        let more = (high - low) / 4 + 2;
        let wanted = high - low + 1 + more * 2;
        let [x, y, z] = wanted.to_array().map(i64::from);
        if x * y * z <= PLACES {
            (self.low, self.count) = (low - more, wanted);
        } else {
            (self.low, self.count) = (low, high - low + 1);
            let [x, y, z] = self.count.to_array().map(i64::from);
            if x * y * z > PLACES {
                log::error!("paint is spread over too large a thing for its small cells");
                self.count = IVec3::ZERO;
            }
        }
        let index = (self.count.x * self.count.y * self.count.z) as usize;
        let first = HEAD + index;
        self.room = (paint.blocks.len() * 3 / 2 + 16) * CELLS + first;
        let mut all = vec![0; self.room];
        all[0] = paint.cell.to_bits();
        for i in 0..3 {
            all[1 + i] = self.low[i] as u32;
            all[4 + i] = self.count[i] as u32;
        }
        self.places.clear();
        self.used = first;
        for (key, cells) in &paint.blocks {
            let Some(slot) = self.slot(*key) else {
                continue;
            };
            all[HEAD + slot] = self.used as u32;
            all[self.used..self.used + CELLS].copy_from_slice(&words(cells));
            self.places.insert(*key, self.used as u32);
            self.used += CELLS;
        }
        scene.set_words(self.material, &all);
    }

    /// Sends what has changed. False if there is no room for it.
    fn change(&mut self, scene: &mut Scene, paint: &Paint) -> bool {
        for key in &paint.touched {
            let cells = paint.blocks.get(key).map(|cells| words(cells));
            if let Some(place) = self.places.get(key) {
                let cells = cells.unwrap_or([0; CELLS]);
                scene.change_words(self.material, *place as usize, &cells);
                continue;
            }
            let Some(cells) = cells else { continue };
            let Some(slot) = self.slot(*key).filter(|_| self.used + CELLS <= self.room) else {
                return false;
            };
            scene.change_words(self.material, self.used, &cells);
            scene.change_words(self.material, HEAD + slot, &[self.used as u32]);
            self.places.insert(*key, self.used as u32);
            self.used += CELLS;
        }
        true
    }
}

/// Brings paint that has changed to the GPU.
pub(crate) fn coat(
    mut scene: ResMut<Scene>,
    mut materials: ResMut<Materials>,
    mut all: Query<(Entity, &mut Paint, Option<&mut Coated>), Changed<Paint>>,
    mut commands: Commands,
) {
    for (entity, mut paint, coated) in &mut all {
        if let Some(mut coated) = coated {
            // The material stays the same, so nobody has to look at it again.
            let coated = coated.bypass_change_detection();
            let is_whole = paint.touched.is_empty();
            if is_whole || !coated.change(&mut scene, &paint) {
                coated.fill(&mut scene, &paint);
            }
        } else {
            let mut coated = Coated {
                material: materials.empty(&mut scene),
                low: IVec3::ZERO,
                count: IVec3::ZERO,
                places: HashMap::default(),
                used: 0,
                room: 0,
            };
            coated.fill(&mut scene, &paint);
            commands.entity(entity).try_insert(coated);
        }
        paint.bypass_change_detection().touched.clear();
    }
}

/// The paint goes with the component.
fn wash(
    gone: On<Remove<Paint>>,
    all: Query<&Coated>,
    mut wears: Query<&mut Wears>,
    mut materials: ResMut<Materials>,
    mut commands: Commands,
) {
    if let Ok(coated) = all.get(gone.entity) {
        materials.free(coated.material);
        // Its own material still looks there, so it gets another one.
        if let Ok(mut wears) = wears.get_mut(gone.entity) {
            wears.set_changed();
        }
        commands.entity(gone.entity).try_remove::<Coated>();
    }
}

/// Paint from a file, with the part "Paint" of a scene.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct PaintFile {
    /// The file, by its path in the project. It does not have to be there yet.
    pub file: String,
    /// How large a cell is if there is none, in metres.
    pub cell: f32,
}

pub(crate) fn read(
    all: Query<(Entity, &PaintFile, Option<&Paint>), Changed<PaintFile>>,
    shown: Option<Res<Shown>>,
    mut commands: Commands,
) {
    for (entity, file, paint) in &all {
        let is_there = |p: &Paint| p.file == file.file && (!p.is_empty() || p.cell == file.cell);
        if paint.is_some_and(is_there) {
            continue;
        }
        let folder = shown
            .as_ref()
            .map_or(PathBuf::new(), |s| s.folder().to_owned());
        let paint = if file.file.is_empty() {
            Paint::new(file.cell)
        } else {
            match std::fs::read(folder.join(&file.file)) {
                Ok(bytes) => Paint::from_bytes(&bytes).unwrap_or_else(|error| {
                    log::error!(file = file.file, "{error}");
                    Paint::new(file.cell)
                }),
                Err(_) => Paint::new(file.cell),
            }
        };
        commands
            .entity(entity)
            .try_insert(paint.kept_in(&file.file));
    }
}

/// Without the part, there is no paint.
fn clean(gone: On<Remove<PaintFile>>, mut commands: Commands) {
    commands.entity(gone.entity).try_remove::<Paint>();
}

/// Paints an entity with a [`MeshInstance`] at a place in the world. One without [`Paint`] gets
/// some. Its material has to have the node "Paint" for anybody to see it. Returns whether anything
/// is different now.
pub fn paint(world: &mut World, entity: Entity, at: Position, brush: &Brush) -> bool {
    let Some(mesh) = world.get::<MeshInstance>(entity).map(|mesh| mesh.0) else {
        return false;
    };
    let transform = world.get::<Transform>(entity).copied().unwrap_or_default();
    let sector = world.get::<Sector>(entity).copied().unwrap_or(at.sector);
    let way = at.sector.way_from(sector) + at.local - transform.translation;
    let own = transform.rotation.inverse() * way;
    let Some(scene) = world.get_resource::<Scene>() else {
        return false;
    };
    let radius = brush.radius.clamp(0.0, 1e4);
    let triangles = scene.triangles_near(mesh, transform.scale, own, radius);
    if triangles.is_empty() {
        return false;
    }
    if let Some(mut paint) = world.get_mut::<Paint>(entity) {
        // Only what is different goes to the GPU.
        let is_new = paint.bypass_change_detection().dab(own, brush, &triangles);
        if is_new {
            paint.set_changed();
        }
        is_new
    } else {
        let mut paint = Paint::new((brush.radius / 8.0).clamp(0.01, 0.25));
        let is_new = paint.dab(own, brush, &triangles);
        world.entity_mut(entity).insert(paint);
        is_new
    }
}

/// Brushes for [`Me`].
pub trait Paints {
    /// Paints an object at a place, such as a footprint on the ground or a burn on a wall:
    /// `me.paint(ground, me.position(), &Brush { radius: 0.2, ..Brush::default() })`. The place
    /// is counted as [`Me::position`] is.
    fn paint(&mut self, what: Entity, at: Vec3, brush: &Brush) -> bool;
}

impl Paints for Me<'_> {
    fn paint(&mut self, what: Entity, at: Vec3, brush: &Brush) -> bool {
        let place = self.place();
        let at = Position::new(place.sector, place.local + (at - self.position()));
        paint(self.world(), what, at, brush)
    }
}

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "Where the paint is kept. The panel Paint makes one with the first stroke.",
        Holds::File(&["apaint"]),
    ),
    Property::new(
        "cell",
        "Finest",
        "How small the smallest spot can be, in metres, for a new file. Smaller ones take much more memory.",
        Holds::Number {
            default: 0.05,
            range: (0.002, 10.0),
            unit: "m",
        },
    ),
];

pub(crate) fn add(app: &mut App) {
    app.add_part(PartKind::new(
        PAINT,
        "Paint",
        "What brushes have put on it. Its material sees that with the node Paint.",
        PROPERTIES,
        |set| PaintFile {
            file: set.text("file").to_owned(),
            cell: set.number("cell"),
        },
    ));
    app.world_mut().add_observer(wash);
    app.world_mut().add_observer(clean);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A square of 4 by 4 m on the ground.
    fn ground() -> Vec<[Vec3; 3]> {
        let [a, b, c, d] =
            [[-2.0, -2.0], [2.0, -2.0], [2.0, 2.0], [-2.0, 2.0]].map(|[x, z]| Vec3::new(x, 0.0, z));
        vec![[a, c, b], [a, d, c]]
    }

    #[test]
    fn a_brush_paints_the_surface_and_not_the_air() {
        let mut paint = Paint::new(0.05);
        let brush = Brush {
            radius: 1.0,
            kind: 2,
            ..Brush::default()
        };
        assert!(paint.dab(Vec3::ZERO, &brush, &ground()));
        assert_eq!(paint.at(Vec3::new(0.01, 0.01, 0.01)), [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(paint.at(Vec3::new(1.2, 0.0, 0.0)), [0.0; 4]);
        assert_eq!(paint.at(Vec3::new(0.0, 0.7, 0.0)), [0.0; 4]);
        let edge = paint.at(Vec3::new(0.75, 0.01, 0.0))[2];
        assert!((0.2..0.8).contains(&edge), "{edge}");
        // Two layers of blocks at most, for a circle of 3 square metres.
        assert!(paint.size() < 3 * 2 * 25 * 256 * 3 / 2, "{}", paint.size());
        assert!(!paint.dab(Vec3::Y * 1.5, &brush, &ground()));
        // Weak strokes come to an end too.
        let away = Brush {
            strength: 0.2,
            soft: 0.1,
            radius: 1.5,
            erases: true,
            ..brush
        };
        for _ in 0..60 {
            paint.dab(Vec3::ZERO, &away, &ground());
        }
        assert!(paint.is_empty());
    }

    #[test]
    fn files_keep_everything_and_damage_is_found() {
        let mut paint = Paint::new(0.1);
        for kind in 0..4 {
            let at = Vec3::new(kind as f32 * 0.5 - 1.0, 0.0, 0.3);
            let brush = Brush {
                kind,
                ..Brush::default()
            };
            paint.dab(at, &brush, &ground());
        }
        let bytes = paint.to_bytes();
        let read = Paint::from_bytes(&bytes).unwrap();
        assert_eq!((read.cell, &read.blocks), (0.1, &paint.blocks));
        assert_eq!(read.to_bytes(), bytes);
        assert!(bytes.len() < paint.size() / 3);
        assert!(Paint::from_bytes(b"something else").is_err());
        assert!(Paint::from_bytes(&bytes[..bytes.len() / 2]).is_err());
        let mut many = bytes.clone();
        many[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(Paint::from_bytes(&many).is_err());
    }
}
