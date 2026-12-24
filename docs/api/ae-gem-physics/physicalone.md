---
title: "PhysicalOne"
description: "What of Physical there is for One of a crowd."
kind: "trait"
package: "ae-gem-physics"
source: "gems/physics/shared/src/scene/physical.rs"
generated: true
---

# PhysicalOne

```rust
use ae_gem_physics::PhysicalOne;
```

What of [`Physical`](physical.md) there is for [`One`](../ae-script/one.md) of a crowd. All of them can ask at the same time.

## What it needs

| Name | What it does |
|---|---|
| [`velocity`](#velocity) | How fast it moves, in m/s along the axes of the world. |
| [`set_velocity`](#set_velocity) | Gives it another speed. |
| [`go`](#go) | Lets a [`Character`](character.md) walk, in m/s along the axes of the world. |
| [`jump`](#jump) | Lets a [`Character`](character.md) jump this high, in metres. |
| [`climb`](#climb) | Lets a [`Character`](character.md) climb for one tick, as [`Physical::climb`](physical.md#climb) does. |
| [`crouch`](#crouch) | Lets a [`Character`](character.md) crouch for one tick, as [`Physical::crouch`](physical.md#crouch) does. |
| [`fling`](#fling) | Throws a [`Character`](character.md), as [`Physical::fling`](physical.md#fling) does. |
| [`ray`](#ray) | The first thing on a way from its place, without itself, up to a distance. |
| [`is_on_ground`](#is_on_ground) | Whether it stands on something that is not too steep. |
| [`around`](#around) | Everything solid that is at least partly in a ball around its place, without itself. |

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

Lets a [`Character`](character.md) walk, in m/s along the axes of the world.

**Parameters**

- `velocity`: `Vec3`

### jump

```rust
fn jump(&mut self, height: f32)
```

Lets a [`Character`](character.md) jump this high, in metres.

**Parameters**

- `height`: `f32`

### climb

```rust
fn climb(&mut self, speed: f32)
```

Lets a [`Character`](character.md) climb for one tick, as [`Physical::climb`](physical.md#climb) does.

**Parameters**

- `speed`: `f32`

### crouch

```rust
fn crouch(&mut self)
```

Lets a [`Character`](character.md) crouch for one tick, as [`Physical::crouch`](physical.md#crouch) does.

### fling

```rust
fn fling(&mut self, velocity: Vec3)
```

Throws a [`Character`](character.md), as [`Physical::fling`](physical.md#fling) does.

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

**Returns** [`Option<Hit>`](hit.md)

### is_on_ground

```rust
fn is_on_ground(&self) -> bool
```

Whether it stands on something that is not too steep. For characters.

**Returns** `bool`

### around

```rust
fn around(&self, radius: f32) -> Vec<Entity>
```

Everything solid that is at least partly in a ball around its place, without itself.

**Parameters**

- `radius`: `f32`

**Returns** `Vec<Entity>`
