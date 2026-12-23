---
title: "Hull"
description: "Something that floats: a ship, a crate or a swimmer."
kind: "component"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# Hull

```rust
use ae_gem_water::Hull;
```

Something that floats: a ship, a crate or a swimmer.

With [`FloatGem`](floatgem.md), an entity with this and a [`Transform`](../ae-world/transform.md) moves on the water. Its
[`Drift`](drift.md) is added by itself. A crate of 1 m, with 60 cm of it under water:

```rust
use ae_gem_water::{FloatGem, Hull, Moment, WaterGem};
use astra_engine::prelude::*;

let mut app = App::new();
app.add_gem(WaterGem).add_gem(FloatGem).init_resource::<Moment>();
app.world_mut().spawn((
    Hull::block(Vec3::ONE, 0.6).unwrap(),
    Transform::at(Vec3::new(5.0, 2.0, 0.0)),
));
app.run_ticks(20).unwrap();
```

An entity that gets it also gets `Transform, Drift`.

## Fields

### balance

`Vec3`

Where it is balanced, from the origin of the entity.

### inertia

`Vec3`

How hard it is to turn around x, y and z, in kg m².

### drag

`Vec3`

How strongly water holds it, along its own x, y and z: the coefficients in the usual
formula for drag. Low along z lets a ship glide.

### damping

`f32`

How fast it loses speed against the water even when slow: the part per second.

### stays_upright

`bool`

Whether it only turns around the upright axis, as a swimmer does.

## Functions

| Name | What it does |
|---|---|
| [`block`](#block) | A block that lies `draught` metres deep in calm water, and weighs as much as the water that it takes the place of. |
| [`swimmer`](#swimmer) | A swimmer of this height, with 90% of the body under water. |
| [`from_parts`](#from_parts) | A hull of any shape with this mass in kilograms. |
| [`mass`](#mass) | Its mass in kilograms. |
| [`parts`](#parts) | Its parts. |
| [`size`](#size) | Its width, height and length around all parts, in metres. |
| [`forces`](#forces) | What the water at this moment does to a hull at a place, for a physics engine. |
| [`step`](#step) | Moves a hull by a step of time: with the water, gravity, and what else pushes it. |

### block

```rust
fn block(size: Vec3, draught: f32) -> Option<Self>
```

A block that lies `draught` metres deep in calm water, and weighs as much as the water
that it takes the place of. Its origin is at the height of the calm surface. The size
is the width, the height and the length. Good for crates, boats and ships.

Returns None if a number is not one, or if it would hardly float: the draught must be
more than 0 and at most 99% of the height.

**Parameters**

- `size`: `Vec3`
- `draught`: `f32`

**Returns** `Option<Self>`

### swimmer

```rust
fn swimmer(height: f32) -> Option<Self>
```

A swimmer of this height, with 90% of the body under water. The origin is at the
surface.

**Parameters**

- `height`: `f32`

**Returns** `Option<Self>`

### from_parts

```rust
fn from_parts(parts: Vec<HullPart>, mass: f32) -> Option<Self>
```

A hull of any shape with this mass in kilograms. The parts together should have the
volume of the whole hull. It floats wherever its mass and their volume are even.

Returns None if a number is not one or cannot be, or without parts or with more than
[`HULL_PARTS`](index.md#hull_parts).

**Parameters**

- `parts`: [`Vec<HullPart>`](hullpart.md)
- `mass`: `f32`

**Returns** `Option<Self>`

### mass

```rust
fn mass(&self) -> f32
```

Its mass in kilograms.

**Returns** `f32`

### parts

```rust
fn parts(&self) -> &[HullPart]
```

Its parts.

**Returns** [`&[HullPart]`](hullpart.md)

### size

```rust
fn size(&self) -> Vec3
```

Its width, height and length around all parts, in metres.

**Returns** `Vec3`

### forces

```rust
fn forces(
    &self,
    waters: &Waters<'_>,
    moment: Moment,
    place: Position,
    rotation: Quat,
    drift: &Drift,
) -> Forces
```

What the water at this moment does to a hull at a place, for a physics engine. `drift`
is how it moves; what else pushes it is not added.

With few steps per second, forces alone can make light things shake.
[`step`](hull.md#step) does not have that problem.

**Parameters**

- `waters`: [`&Waters<'_>`](waters.md)
- `moment`: [`Moment`](moment.md)
- `place`: [`Position`](../ae-world/position.md)
- `rotation`: `Quat`
- `drift`: [`&Drift`](drift.md)

**Returns** [`Forces`](forces.md)

### step

```rust
fn step(
    &self,
    waters: &Waters<'_>,
    moment: Moment,
    place: Position,
    rotation: Quat,
    drift: &mut Drift,
    time: f32,
) -> (Position, Quat)
```

Moves a hull by a step of time: with the water, gravity, and what else pushes it.

The step looks for the speed that fits to the forces at its end (the implicit Euler
method), so even long steps never add energy, for light and for heavy things.

**Parameters**

- `waters`: [`&Waters<'_>`](waters.md)
- `moment`: [`Moment`](moment.md)
- `place`: [`Position`](../ae-world/position.md)
- `rotation`: `Quat`
- `drift`: [`&mut Drift`](drift.md)
- `time`: `f32`

**Returns** [`(Position, Quat)`](../ae-world/position.md)

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
