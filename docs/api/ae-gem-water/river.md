---
title: "River"
description: "A river."
kind: "component"
package: "ae-gem-water"
source: "gems/water/shared/src/river.rs"
generated: true
---

# River

```rust
use ae_gem_water::River;
```

A river. Spawn it as an entity, or give it to [`Bodies`](bodies.md). It does not
change; to change it, make another. Copies share their points.

## Functions

| Name | What it does |
|---|---|
| [`mesh`](#mesh) | The surface as triangles, as if there were no other water. |
| [`new`](#new) | A river through these points, from its source to its mouth. |
| [`with_longest`](#with_longest) | The same river with waves of up to this many metres, instead of those that its width has room for. |
| [`into_water`](#into_water) | The same river, flowing into another water with this level. |
| [`out_of_water`](#out_of_water) | The same river, coming out of another water, as the first points must be in it. |
| [`sector`](#sector) | The sector whose middle its points are given from. |
| [`length`](#length) | How long it is, in metres. |
| [`widest`](#widest) | Its greatest width, in metres. |
| [`longest`](#longest) | The length of its longest waves, in metres. |
| [`line`](#line) | The points of its curve: x and z from the middle of its sector, and the height of the water between them. |

### mesh

```rust
fn mesh(&self) -> WaterMesh
```

The surface as triangles, as if there were no other water.

**Returns** [`WaterMesh`](watermesh.md)

### new

```rust
fn new(sector: Sector, points: &[RiverPoint]) -> Result<Self, Refused>
```

A river through these points, from its source to its mouth. Between them it is a smooth
curve.

#### Errors

If a number is not one or cannot be, if the river goes up, or if it turns more tightly
than it is wide.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `points`: [`&[RiverPoint]`](riverpoint.md)

**Returns** [`Result<Self, Refused>`](refused.md)

### with_longest

```rust
fn with_longest(&self, longest: f32) -> Result<Self, Refused>
```

The same river with waves of up to this many metres, instead of those that its width
has room for.

#### Errors

If it is not a number or negative.

**Parameters**

- `longest`: `f32`

**Returns** [`Result<Self, Refused>`](refused.md)

### into_water

```rust
fn into_water(
    &self,
    level: f32,
    is_in: impl Fn(Position) -> bool,
) -> Result<Self, Refused>
```

The same river, flowing into another water with this level. `is_in` says whether a
place is in that water; the river must have points there. Before the shore the river
comes down to exactly that level and its waves end, so that there is no step. Beyond
it, the current fades.

#### Errors

If the river does not reach the water.

```rust
// Into the sea:
let river = river.into_water(0.0, |place| bed.depth(place, 0.0) > 0.0)?;
// Into a lake: river.into_water(lake.level(), |place| lake.distance(place) > 0.0)?;
```

**Parameters**

- `level`: `f32`
- `is_in`: [`impl Fn(Position) -> bool`](../ae-world/position.md)

**Returns** [`Result<Self, Refused>`](refused.md)

### out_of_water

```rust
fn out_of_water(
    &self,
    level: f32,
    is_in: impl Fn(Position) -> bool,
) -> Result<Self, Refused>
```

The same river, coming out of another water, as the first points must be in it.
Everything else is as for [`into_water`](river.md#into_water).

#### Errors

If the river does not begin in the water, or never leaves it.

**Parameters**

- `level`: `f32`
- `is_in`: [`impl Fn(Position) -> bool`](../ae-world/position.md)

**Returns** [`Result<Self, Refused>`](refused.md)

### sector

```rust
fn sector(&self) -> Sector
```

The sector whose middle its points are given from.

**Returns** [`Sector`](../ae-world/sector.md)

### length

```rust
fn length(&self) -> f32
```

How long it is, in metres.

**Returns** `f32`

### widest

```rust
fn widest(&self) -> f32
```

Its greatest width, in metres.

**Returns** `f32`

### longest

```rust
fn longest(&self) -> f32
```

The length of its longest waves, in metres.

**Returns** `f32`

### line

```rust
fn line(&self) -> impl Iterator<Item = Vec3>
```

The points of its curve: x and z from the middle of its sector, and the height of the
water between them.

**Returns** `impl Iterator<Item = Vec3>`

## Traits

`Clone`, `Component`, `Debug`, `From`, `PartialEq`
