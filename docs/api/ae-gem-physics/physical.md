---
title: "Physical"
description: "Physics for Me."
kind: "trait"
package: "ae-gem-physics"
source: "gems/physics/shared/src/scene/physical.rs"
generated: true
---

# Physical

```rust
use ae_gem_physics::Physical;
```

Physics for [`Me`](../ae-script/me.md). What needs a body does nothing on an object without one.

## What it needs

| Name | What it does |
|---|---|
| [`velocity`](#velocity) | How fast it moves, in m/s along the axes of the world. |
| [`set_velocity`](#set_velocity) | Gives it another speed at once. |
| [`spin`](#spin) | How fast it turns, in degrees in a second around the axes of the world. |
| [`set_spin`](#set_spin) | Lets it turn at another speed at once. |
| [`push`](#push) | Pushes it for a tick, in newtons. |
| [`kick`](#kick) | Pushes it once, like a hit: a body of 1 kg is 1 m/s faster after 1. |
| [`go`](#go) | Lets a [`Character`](character.md) walk, in m/s along the axes of the world. |
| [`jump`](#jump) | Lets a [`Character`](character.md) jump this high, in metres, as soon as it stands on something. |
| [`climb`](#climb) | Lets a [`Character`](character.md) climb for one tick, in m/s, or down if it is less than 0. |
| [`crouch`](#crouch) | Lets a [`Character`](character.md) make itself small for one tick. |
| [`fling`](#fling) | Throws a [`Character`](character.md) with a speed in m/s along the axes of the world, such as by a hit or a trampoline. |
| [`is_on_ground`](#is_on_ground) | Whether it stands on something that is not too steep. |
| [`is_held`](#is_held) | Whether a [`Joint`](joint.md) still holds it. |
| [`let_go`](#let_go) | Lets go of what its [`Joint`](joint.md) holds. |
| [`run_motor`](#run_motor) | Lets the motor of its hinge or slider run at another speed, in degrees in a second or in m/s. |
| [`touching`](#touching) | Everything solid that it touches. |
| [`ray`](#ray) | The first thing on a way from its place, without itself, up to a distance. |
| [`pointed`](#pointed) | The first thing under the pointer of the mouse, without itself, up to a distance from the camera. |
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

Gives it another speed at once.

**Parameters**

- `velocity`: `Vec3`

### spin

```rust
fn spin(&self) -> Vec3
```

How fast it turns, in degrees in a second around the axes of the world.

**Returns** `Vec3`

### set_spin

```rust
fn set_spin(&mut self, degrees: Vec3)
```

Lets it turn at another speed at once.

**Parameters**

- `degrees`: `Vec3`

### push

```rust
fn push(&mut self, force: Vec3)
```

Pushes it for a tick, in newtons. Do it in every
`fixed_update` for something that goes on, like an engine.

**Parameters**

- `force`: `Vec3`

### kick

```rust
fn kick(&mut self, impulse: Vec3)
```

Pushes it once, like a hit: a body of 1 kg is 1 m/s faster after 1.

**Parameters**

- `impulse`: `Vec3`

### go

```rust
fn go(&mut self, velocity: Vec3)
```

Lets a [`Character`](character.md) walk, in m/s along the axes of the world. It goes
on until it is told something else, so tell it to stop too.

**Parameters**

- `velocity`: `Vec3`

### jump

```rust
fn jump(&mut self, height: f32)
```

Lets a [`Character`](character.md) jump this high, in metres, as soon as it stands on
something.

**Parameters**

- `height`: `f32`

### climb

```rust
fn climb(&mut self, speed: f32)
```

Lets a [`Character`](character.md) climb for one tick, in m/s, or down if it is less
than 0. Say it in every tick, as long as it holds on to the ladder.

**Parameters**

- `speed`: `f32`

### crouch

```rust
fn crouch(&mut self)
```

Lets a [`Character`](character.md) make itself small for one tick. Say it in every
tick, as long as it crouches. It stands up once there is room above it.

### fling

```rust
fn fling(&mut self, velocity: Vec3)
```

Throws a [`Character`](character.md) with a speed in m/s along the axes of the world,
such as by a hit or a trampoline.

**Parameters**

- `velocity`: `Vec3`

### is_on_ground

```rust
fn is_on_ground(&self) -> bool
```

Whether it stands on something that is not too steep.

**Returns** `bool`

### is_held

```rust
fn is_held(&self) -> bool
```

Whether a [`Joint`](joint.md) still holds it. One that breaks is gone.

**Returns** `bool`

### let_go

```rust
fn let_go(&mut self)
```

Lets go of what its [`Joint`](joint.md) holds.

### run_motor

```rust
fn run_motor(&mut self, speed: f32)
```

Lets the motor of its hinge or slider run at another speed, in degrees in a second or in
m/s. It needs a strength, which is set in the editor.

**Parameters**

- `speed`: `f32`

### touching

```rust
fn touching(&self) -> Vec<Entity>
```

Everything solid that it touches.

**Returns** `Vec<Entity>`

### ray

```rust
fn ray(&self, way: Vec3, reach: f32) -> Option<Hit>
```

The first thing on a way from its place, without itself, up to a distance.

**Parameters**

- `way`: `Vec3`
- `reach`: `f32`

**Returns** [`Option<Hit>`](hit.md)

### pointed

```rust
fn pointed(&mut self, reach: f32) -> Option<Hit>
```

The first thing under the pointer of the mouse, without itself, up to a distance from the
camera. For shooting and for clicking on things.

**Parameters**

- `reach`: `f32`

**Returns** [`Option<Hit>`](hit.md)

### around

```rust
fn around(&self, radius: f32) -> Vec<Entity>
```

Everything solid that is at least partly in a ball around its place, without itself.

**Parameters**

- `radius`: `f32`

**Returns** `Vec<Entity>`
