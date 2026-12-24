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
| [`new`](#new) | Begins to change land. |
| [`land`](#land) | What it changes. |
| [`height`](#height) | The height of the ground in metres. |
| [`touch`](#touch) | Touches the land with a brush. |
| [`ramp`](#ramp) | Makes a way from one place to another that goes up evenly. |
| [`finish`](#finish) | Ends a stroke, so that it can be taken back. |
| [`step`](#step) | Takes the last stroke back, or does it again. |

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
