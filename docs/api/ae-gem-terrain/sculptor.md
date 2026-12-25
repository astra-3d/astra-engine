---
title: "Sculptor"
description: "Changes Land, stroke by stroke, and takes strokes back."
kind: "struct"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/sculpt.rs"
generated: true
---

# Sculptor

```rust
use ae_gem_terrain::Sculptor;
```

Changes [`Land`](land.md), stroke by stroke, and takes strokes back. All copies of the land show the
changes at once. [`Land::save`](land.md#save) writes them into the files.

## Functions

| Name | What it does |
|---|---|
| [`way`](#way) | Lays a way along these places. |
| [`copy`](#copy) | Takes the form of the ground in a square around a place. |
| [`stamp`](#stamp) | Adds a stamp to the ground, as large as the brush, which also says how it ends at the edge. |
| [`new`](#new) | Begins to change land. |
| [`land`](#land) | What it changes. |
| [`height`](#height) | The height of the ground in metres. |
| [`touch`](#touch) | Touches the land with a brush. |
| [`ramp`](#ramp) | Makes a way from one place to another that goes up evenly. |
| [`add_sectors`](#add_sectors) | Adds level land where there is none. |
| [`remove_sector`](#remove_sector) | Takes a sector away, with everything on it. |
| [`finish`](#finish) | Ends a stroke, so that it can be taken back. |
| [`step`](#step) | Takes the last stroke back, or does it again. |

### way

```rust
fn way(&mut self, places: &[Position], way: &Way) -> Result<()>
```

Lays a way along these places. Corners get round, and it goes up and down evenly, so it
cuts through hills and fills valleys as far as [`Way::steepest`](way.md#steepest) asks for that.

#### Errors

If a page cannot be read. What was done before that is still part of the stroke.

**Parameters**

- `places`: [`&[Position]`](../ae-world/position.md)
- `way`: [`&Way`](way.md)

**Returns** `Result<()>`

### copy

```rust
fn copy(&mut self, at: Position, radius: f32) -> Result<Option<Stamp>>
```

Takes the form of the ground in a square around a place. It counts from the mean height at
the edge, so it fits on other ground. None where there is no land.

#### Errors

If a page cannot be read.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`

**Returns** [`Result<Option<Stamp>>`](stamp.md)

### stamp

```rust
fn stamp(
    &mut self,
    at: Position,
    brush: &LandBrush,
    stamp: &Stamp,
    press: Press,
) -> Result<()>
```

Adds a stamp to the ground, as large as the brush, which also says how it ends at the
edge.

#### Errors

If a page cannot be read. Nothing has changed then.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `brush`: [`&LandBrush`](landbrush.md)
- `stamp`: [`&Stamp`](stamp.md)
- `press`: [`Press`](press.md)

**Returns** `Result<()>`

### new

```rust
fn new(land: Land) -> Self
```

Begins to change land.

**Parameters**

- `land`: [`Land`](land.md)

**Returns** `Self`

### land

```rust
fn land(&self) -> &Land
```

What it changes.

**Returns** [`&Land`](land.md)

### height

```rust
fn height(&self, at: Position) -> Result<Option<f32>>
```

The height of the ground in metres. None where there is no land.

#### Errors

If a page cannot be read.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)

**Returns** `Result<Option<f32>>`

### touch

```rust
fn touch(&mut self, at: Position, brush: &LandBrush, tool: Tool) -> Result<()>
```

Touches the land with a brush. Touches until [`finish`](sculptor.md#finish) are one stroke.

#### Errors

If a page cannot be read. Nothing has changed then.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `brush`: [`&LandBrush`](landbrush.md)
- `tool`: [`Tool`](tool.md)

**Returns** `Result<()>`

### ramp

```rust
fn ramp(&mut self, from: Position, to: Position, width: f32, soft: f32) -> Result<()>
```

Makes a way from one place to another that goes up evenly. `width` is in metres, and `soft`
is the part of it that goes over into the land beside it, from 0 to 1.

#### Errors

If a page cannot be read. Nothing has changed then.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `to`: [`Position`](../ae-world/position.md)
- `width`: `f32`
- `soft`: `f32`

**Returns** `Result<()>`

### add_sectors

```rust
fn add_sectors(&mut self, area: Area) -> bool
```

Adds level land where there is none. Returns whether there was room for it: land has at
most 10 million sectors.

**Parameters**

- `area`: [`Area`](area.md)

**Returns** `bool`

### remove_sector

```rust
fn remove_sector(&mut self, sector: Sector) -> Result<()>
```

Takes a sector away, with everything on it. The last one stays.

#### Errors

If a page cannot be read. The sector is still there then.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)

**Returns** `Result<()>`

### finish

```rust
fn finish(&mut self) -> bool
```

Ends a stroke, so that it can be taken back. Returns whether it has changed anything.

**Returns** `bool`

### step

```rust
fn step(&mut self, is_back: bool) -> bool
```

Takes the last stroke back, or does it again. Returns whether there was one.

**Parameters**

- `is_back`: `bool`

**Returns** `bool`

## Traits

`Debug`
