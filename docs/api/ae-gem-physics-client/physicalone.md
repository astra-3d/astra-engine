---
title: "PhysicalOne"
description: "What of Physical there is for One of a crowd."
kind: "trait"
package: "ae-gem-physics-client"
source: "gems/physics/client/src/physical.rs"
generated: true
---

# PhysicalOne

```rust
use ae_gem_physics_client::PhysicalOne;
```

What of [`Physical`](physical.md) there is for [`One`](../ae-script/one.md) of a crowd. All of them can ask at the same time.

## What it needs

| Name | What it does |
|---|---|
| [`velocity`](#velocity) | How fast it moves, in m/s along the axes of the world. |
| [`set_velocity`](#set_velocity) | Gives it another speed. |
| [`go`](#go) | Lets a [`Character`](../ae-gem-physics/character.md) walk, in m/s along the axes of the world. |
| [`ray`](#ray) | The first thing on a way from its place, without itself, up to a distance. |

### velocity

```rust
fn velocity(&self) -> Vec3
```

How fast it moves, in m/s along the axes of the world.

**Returns** `Vec3`

### set_velocity

```rust
fn set_velocity(&mut self, velocity: Vec3)
```

Gives it another speed.

**Parameters**

- `velocity`: `Vec3`

### go

```rust
fn go(&mut self, velocity: Vec3)
```

Lets a [`Character`](../ae-gem-physics/character.md) walk, in m/s along the axes of the world.

**Parameters**

- `velocity`: `Vec3`

### ray

```rust
fn ray(&self, way: Vec3, reach: f32) -> Option<Hit>
```

The first thing on a way from its place, without itself, up to a distance.

**Parameters**

- `way`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<Hit>`](../ae-gem-physics/hit.md)
