---
title: "Bed"
description: "The bed of the sea: how high the ground is below it."
kind: "resource"
package: "ae-gem-water"
source: "gems/water/shared/src/bed/mod.rs"
generated: true
---

# Bed

```rust
use ae_gem_water::Bed;
```

The bed of the sea: how high the ground is below it.

Servers and clients have it from the same file, so that they agree on the depth. Between
its points it is bilinear except where fitted to shore triangles. Sectors that it does not have are deep sea, or land in a
[`dry`](bed.md#dry) world.

## Functions

| Name | What it does |
|---|---|
| [`cook`](#cook) | Makes the bed of a rectangle of sectors: `size` of them along x and z, beginning with `first`. |
| [`open`](#open) | Reads a whole bed. |
| [`from_bytes`](#from_bytes) | Reads a whole bed from the bytes of a file. |
| [`to_bytes`](#to_bytes) | The bytes of a file with this bed. |
| [`save`](#save) | Writes the bed to a file. |
| [`deep`](#deep) | Deep sea everywhere. |
| [`dry`](#dry) | A world without a sea. |
| [`level`](#level) | The level that it was made for. |
| [`outside`](#outside) | What stands for every sector without a page. |
| [`insert`](#insert) | Adds the page of a sector, or replaces it. |
| [`fit_shore`](#fit_shore) | Fits the shoreline to 129 × 129 ground heights in metres at 2 m intervals. |
| [`remove`](#remove) | Forgets a page. |
| [`shelter`](#shelter) | Keeps the waves that run to the shore away from a place, such as the mouth of a river or a harbour. |
| [`page`](#page) | The page of a sector. |
| [`pages`](#pages) | All pages, in no order. |
| [`height`](#height) | The height of the ground in metres, between [`BED_LOWEST`](index.md#bed_lowest) below the level and [`BED_HIGHEST`](index.md#bed_highest) above it. |
| [`depth`](#depth) | How deep water with this level is at a place. |
| [`shallow`](#shallow) | What the waves of a sea with this level feel at a place. |
| [`under`](#under) | The same for many places around one, each given by the metres from `position` along x and z. |
| [`shore`](#shore) | How the sea reaches the shore from here. |
| [`coast`](#coast) | What waves that run to the shore need to know of a place, for water with this level. |

### cook

```rust
fn cook(
    first: Sector,
    size: [u32; 2],
    level: f32,
    ground: impl Fn(Position) -> f32 + Sync,
) -> Result<Self>
```

Makes the bed of a rectangle of sectors: `size` of them along x and z, beginning with
`first`.

`ground` gives the height of the ground at a place, and is asked by all cores at once,
also up to one sector outside of the rectangle. The same place must always give the
same height. Land from the terrain gem can be asked with `Relief::height`; give a very
low height where there is none. `level` is the height of the sea.

Beyond the rectangle the sea is deep, so it should go on until land is out of reach.

```rust
use ae_gem_water::Bed;
use astra_engine::prelude::*;

// A beach that rises towards x.
let height = |place: Position| {
    let way = place - Position::default();
    (way.x * 0.05).clamp(-100.0, 50.0)
};
let bed = Bed::cook(Sector::new(-1, 0), [2, 1], 0.0, height).unwrap();
let place = Position::new(Sector::ORIGIN, Vec3::new(-40.0, 0.0, 3.0));
assert!((bed.depth(place, 0.0) - 2.0).abs() < 0.01);
```

#### Errors

If the level or a height is not a number.

**Parameters**

- `first`: [`Sector`](../ae-world/sector.md)
- `size`: `[u32; 2]`
- `level`: `f32`
- `ground`: [`impl Fn(Position) -> f32 + Sync`](../ae-world/position.md)

**Returns** `Result<Self>`

### open

```rust
fn open(path: impl AsRef<Path>) -> Result<Self>
```

Reads a whole bed.

#### Errors

If the file cannot be read, is damaged, or needs more than 1 GB. Then use [`BedFile`](bedfile.md).

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### from_bytes

```rust
fn from_bytes(bytes: &[u8]) -> Result<Self>
```

Reads a whole bed from the bytes of a file.

#### Errors

As [`open`](bed.md#open).

**Parameters**

- `bytes`: `&[u8]`

**Returns** `Result<Self>`

### to_bytes

```rust
fn to_bytes(&self) -> Vec<u8>
```

The bytes of a file with this bed. The same bed always gives the same bytes.

**Returns** `Vec<u8>`

### save

```rust
fn save(&self, path: impl AsRef<Path>) -> Result<()>
```

Writes the bed to a file. What was there is replaced.

#### Errors

If writing fails.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<()>`

### deep

```rust
fn deep(level: f32) -> Self
```

Deep sea everywhere. `level` is the height of the water at rest that pages are made
for.

**Parameters**

- `level`: `f32`

**Returns** `Self`

### dry

```rust
fn dry() -> Self
```

A world without a sea.

**Returns** `Self`

### level

```rust
fn level(&self) -> f32
```

The level that it was made for.

**Returns** `f32`

### outside

```rust
fn outside(&self) -> BedPoint
```

What stands for every sector without a page.

**Returns** [`BedPoint`](index.md#bedpoint)

### insert

```rust
fn insert(&mut self, sector: Sector, page: Page)
```

Adds the page of a sector, or replaces it. For worlds that are too large to be loaded
whole; see [`BedFile::read`](bedfile.md#read).

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `page`: [`Page`](page.md)

### fit_shore

```rust
fn fit_shore(
    &mut self,
    sector: Sector,
    tile: usize,
    heights: impl ExactSizeIterator<Item = f32>,
) -> Result<()>
```

Fits the shoreline to 129 × 129 ground heights in metres at 2 m intervals.
The sector contains 4 × 4 tiles. Both tiles and heights run first along x,
then z, from the lowest corner. Adjacent tiles share their edge vertices.

#### Errors

The sector must be loaded, the tile in 0..16 and all heights finite.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `tile`: `usize`
- `heights`: `impl ExactSizeIterator<Item = f32>`

**Returns** `Result<()>`

### remove

```rust
fn remove(&mut self, sector: Sector) -> bool
```

Forgets a page. Returns whether it was there.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** `bool`

### shelter

```rust
fn shelter(&mut self, position: Position, radius: f32)
```

Keeps the waves that run to the shore away from a place, such as the mouth of a river or
a harbour. There are none up to half of `radius` metres away, and all of them from
`radius` on. Waves of the open sea still come.

Rivers have no such waves, so without this there can be a step where one flows into the
sea.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `radius`: `f32`

### page

```rust
fn page(&self, sector: Sector) -> Option<&Page>
```

The page of a sector. None if it is all like [`outside`](bed.md#outside), or not loaded.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** [`Option<&Page>`](page.md)

### pages

```rust
fn pages(&self) -> impl Iterator<Item = (Sector, &Page)>
```

All pages, in no order.

**Returns** [`impl Iterator<Item = (Sector, &Page)>`](../ae-world/sector.md)

### height

```rust
fn height(&self, position: Position) -> f32
```

The height of the ground in metres, between [`BED_LOWEST`](index.md#bed_lowest) below the level and
[`BED_HIGHEST`](index.md#bed_highest) above it.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** `f32`

### depth

```rust
fn depth(&self, position: Position, level: f32) -> f32
```

How deep water with this level is at a place. Negative on land.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `level`: `f32`

**Returns** `f32`

### shallow

```rust
fn shallow(&self, position: Position, level: f32) -> Shallow
```

What the waves of a sea with this level feel at a place. The level may be up to 2 m
above the one that the bed was made for.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `level`: `f32`

**Returns** [`Shallow`](shallow.md)

### under

```rust
fn under(&self, position: Position, level: f32) -> impl Fn([f32; 2]) -> Shallow + '_
```

The same for many places around one, each given by the metres from `position` along x
and z. What [`Waves::surface_over`](waves.md#surface_over) asks for.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `level`: `f32`

**Returns** [`impl Fn([f32; 2]) -> Shallow + '_`](shallow.md)

### shore

```rust
fn shore(&self, position: Position) -> Option<Shore>
```

How the sea reaches the shore from here. None on land, and 600 m or more from it.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** [`Option<Shore>`](shore.md)

### coast

```rust
fn coast(&self, position: Position, level: f32) -> Coast
```

What waves that run to the shore need to know of a place, for water with this level.
`ground_at` in `points.wgsl` does the same.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `level`: `f32`

**Returns** [`Coast`](coast.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`, `Resource`
