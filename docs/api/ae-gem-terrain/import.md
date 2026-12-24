---
title: "Import"
description: "Land from a grey picture: PNG with 8 or 16 bits, RAW and R16 with 16 bits, or TIFF, also those with elevations of the real world."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/import.rs"
generated: true
---

# Import

```rust
use ae_gem_terrain::Import;
```

Land from a grey picture: PNG with 8 or 16 bits, RAW and R16 with 16 bits, or TIFF, also those
with elevations of the real world.

A file with a name such as `alps_x3_y7.png` is one of several tiles. The others are found by
their names. Files are read piece by piece, so they can be larger than the memory.

## Fields

### spacing

`[f64; 2]`

From one height to the next along x and z, in metres.

### range

`[f32; 2]`

The lowest and the highest place, in metres.

## Functions

| Name | What it does |
|---|---|
| [`open`](#open) | Looks at a file and the tiles beside it. |
| [`mask`](#mask) | Adds a picture that says how much there is of one of the [`LAYERS`](index.md#layers), by its number. |
| [`size`](#size) | Heights along x and z. |
| [`tiles`](#tiles) | How many files the heights are in. |
| [`knows_heights`](#knows_heights) | Whether the files say how high places are, so that [`range`](import.md#range) is known. |
| [`metres`](#metres) | The length of the sides, in metres. |
| [`area`](#area) | The sectors around the origin that it covers. |
| [`scale`](#scale) | The finest scale for its heights. |

### open

```rust
fn open(path: impl AsRef<Path>) -> Result<Self>
```

Looks at a file and the tiles beside it.

Where a file says how large it is and how high places are, that is taken over. Others get
2 m from one height to the next, and 512 m from the lowest to the highest place.

#### Errors

If it cannot be read, or tiles are missing.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** `Result<Self>`

### mask

```rust
fn mask(&mut self, layer: usize, path: impl AsRef<Path>) -> Result<()>
```

Adds a picture that says how much there is of one of the [`LAYERS`](index.md#layers), by its number. It
covers the same land, but can have another size. What they leave free is grass. Without any,
steep ground is rock.

#### Errors

If it cannot be read.

**Parameters**

- `layer`: `usize`
- `path`: `impl AsRef<Path>`

**Returns** `Result<()>`

### size

```rust
fn size(&self) -> [usize; 2]
```

Heights along x and z.

**Returns** `[usize; 2]`

### tiles

```rust
fn tiles(&self) -> usize
```

How many files the heights are in.

**Returns** `usize`

### knows_heights

```rust
fn knows_heights(&self) -> bool
```

Whether the files say how high places are, so that [`range`](import.md#range) is known.

**Returns** `bool`

### metres

```rust
fn metres(&self) -> [f64; 2]
```

The length of the sides, in metres.

**Returns** `[f64; 2]`

### area

```rust
fn area(&self) -> Option<Area>
```

The sectors around the origin that it covers. The last ones may reach over its edge, where
the land goes on at the height of the edge. None if that would be too much land.

**Returns** [`Option<Area>`](area.md)

### scale

```rust
fn scale(&self) -> Scale
```

The finest scale for its heights.

**Returns** [`Scale`](scale.md)

## Traits

`Debug`, `Source`
