---
title: "Walk"
description: "Where a Character wants to go."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/character.rs"
generated: true
---

# Walk

```rust
use ae_gem_physics::Walk;
```

Where a [`Character`](character.md) wants to go. It keeps on until this changes.

## Fields

### velocity

`Vec3`

Metres in a second along the axes of the world. Its height does not matter.

## Functions

| Name | What it does |
|---|---|
| [`to`](#to) | Walks this way, in m/s along the axes of the world. |
| [`jump`](#jump) | Jumps this high, in metres, as soon as it stands on something. |
| [`climb`](#climb) | Holds on to something for one tick, such as a ladder, and climbs at a speed in m/s, or down if it is less than 0. |
| [`slip`](#slip) | Gets past other characters for one tick as if they were not there, such as in a narrow door. |
| [`crouch`](#crouch) | Makes itself small for one tick, as low as [`Character::crouch`](character.md#crouch) says. |
| [`fling`](#fling) | Is thrown with a speed in m/s, from the ground or in the air, such as by a hit or a trampoline. |

### to

```rust
fn to(velocity: Vec3) -> Self
```

Walks this way, in m/s along the axes of the world.

**Parameters**

- `velocity`: `Vec3`

**Returns** `Self`

### jump

```rust
fn jump(&mut self, height: f32)
```

Jumps this high, in metres, as soon as it stands on something. It forgets about it after
[`Character::grace`](character.md#grace).

**Parameters**

- `height`: `f32`

### climb

```rust
fn climb(&mut self, speed: f32)
```

Holds on to something for one tick, such as a ladder, and climbs at a speed in m/s, or down
if it is less than 0. Say it in every tick, or it falls. Other characters are not in its
way, as it could not go round them.

**Parameters**

- `speed`: `f32`

### slip

```rust
fn slip(&mut self)
```

Gets past other characters for one tick as if they were not there, such as in a narrow
door. Once nobody says it any more, they move apart.

### crouch

```rust
fn crouch(&mut self)
```

Makes itself small for one tick, as low as [`Character::crouch`](character.md#crouch) says. Its feet stay where
they are. Say it in every tick, or it stands up as soon as there is room above it.

### fling

```rust
fn fling(&mut self, velocity: Vec3)
```

Is thrown with a speed in m/s, from the ground or in the air, such as by a hit or a
trampoline. From there on it flies as usual.

**Parameters**

- `velocity`: `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
