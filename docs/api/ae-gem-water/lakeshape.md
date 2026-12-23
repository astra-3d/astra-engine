---
title: "LakeShape"
description: "How a lake is meant to be."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/lake.rs"
generated: true
---

# LakeShape

```rust
use ae_gem_water::LakeShape;
```

How a lake is meant to be. [`Lake::new`](lake.md#new) makes one from it.

## Fields

### outline

`Vec<Vec2>`

The bank, as x and z in metres from the middle of the lake's sector, in either
direction. It may reach into other sectors, up to 16 km.

### islands

`Vec<Vec<Vec2>>`

The banks of islands.

### level

`f32`

The height of the water at rest, in metres above 0.

### depth

`f32`

How deep it is at most, in metres.

### bank

`f32`

By how many metres it gets deeper with each metre from the bank.

### longest

`Option<f32>`

The length of its longest waves in metres. None works it out from its size; see
[`longest_wave`](index.md#longest_wave).

## Functions

### fit

```rust
fn fit(
    &mut self,
    sector: Sector,
    ground: impl Fn(Position) -> Option<f32>,
) -> Result<(), Refused>
```

Sets [`depth`](lakeshape.md#depth) and [`bank`](lakeshape.md#bank) from the ground, which this asks
at about a thousand places. The slope is one that nine of ten places keep to, so that
waves do not go below the ground.

#### Errors

As [`Lake::new`](lake.md#new), and if there is no ground below the level.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `ground`: [`impl Fn(Position) -> Option<f32>`](../ae-world/position.md)

**Returns** [`Result<(), Refused>`](refused.md)

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
