---
title: "Waters"
description: "All water of a world: the sea, lakes and rivers."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/waters.rs"
generated: true
---

# Waters

```rust
use ae_gem_water::Waters;
```

All water of a world: the sea, lakes and rivers.

In a system, take [`WaterNow`](waternow.md) as a parameter instead.

## Fields

### waves

[`&'a Waves`](waves.md)

The waves, and the level of the sea.

### bed

[`&'a Bed`](bed.md)

How deep the sea is.

### bodies

[`&'a Bodies`](bodies.md)

Lakes and rivers.

## Functions

| Name | What it does |
|---|---|
| [`ride`](#ride) | How a ship of this length and width lies on the water, worked out from nothing but the water. |
| [`river_mesh`](#river_mesh) | The surface of a river that meets the lakes and the sea that are here. |
| [`calm`](#calm) | The water at a place without its waves, or none on land. |
| [`at`](#at) | The water at a place and a moment, or none on land. |
| [`moving`](#moving) | The same, and how fast the water itself moves there: with the current, and back and forth with the waves. |
| [`under`](#under) | How many metres a point is under the surface with its waves. |

### ride

```rust
fn ride(
    &self,
    place: Position,
    heading: f32,
    length: f32,
    width: f32,
    moment: Moment,
) -> Option<Ride>
```

How a ship of this length and width lies on the water, worked out from nothing but the
water. `heading` is the turn around the upright axis in radians; at 0 it faces negative
z.

For ships that others steer: a server sends only where they are and their heading, and
each client puts them on the water that it draws. There is no state, so nothing can
drift apart. None if there is no water.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `heading`: `f32`
- `length`: `f32`
- `width`: `f32`
- `moment`: [`Moment`](moment.md)

**Returns** [`Option<Ride>`](ride.md)

### river_mesh

```rust
fn river_mesh(&self, river: &River) -> WaterMesh
```

The surface of a river that meets the lakes and the sea that are here. Points that are
in another water have what rules there: the same level, and the same waves.

**Parameters**

- `river`: [`&River`](river.md)

**Returns** [`WaterMesh`](watermesh.md)

### calm

```rust
fn calm(&self, position: Position) -> Option<Calm>
```

The water at a place without its waves, or none on land. The height of `position` does
not matter.

Where a river meets a lake or the sea, that water rules, and the river only adds its
current.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)

**Returns** [`Option<Calm>`](calm.md)

### at

```rust
fn at(&self, position: Position, moment: Moment) -> Option<Water>
```

The water at a place and a moment, or none on land. The height of `position` does not
matter.

Waves that run to the shore are part of it, and so is the thin water that they send up
the beach: there, `depth` is 0. Where the crest of a breaking wave hangs over, this is
the highest of the surfaces above each other.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)

**Returns** [`Option<Water>`](water.md)

### moving

```rust
fn moving(&self, position: Position, moment: Moment) -> Option<(Water, Vec3)>
```

The same, and how fast the water itself moves there: with the current, and back and
forth with the waves.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)

**Returns** [`Option<(Water, Vec3)>`](water.md)

### under

```rust
fn under(&self, position: Position, moment: Moment) -> Option<f32>
```

How many metres a point is under the surface with its waves. None above it, and on
land.

**Parameters**

- `position`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)

**Returns** `Option<f32>`

## Traits

`Clone`, `Copy`, `Debug`
