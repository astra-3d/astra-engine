---
title: "Pushes"
description: "What acts on a free body in the next tick."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Pushes

```rust
use ae_gem_physics::Pushes;
```

What acts on a free body in the next tick. It is empty again afterwards.

## Functions

| Name | What it does |
|---|---|
| [`push`](#push) | Pushes it for the whole tick, in newtons. |
| [`push_at`](#push_at) | The same at a point, given by the way from the place of the entity to it. |
| [`kick`](#kick) | Pushes it once and at once, like a hit or a jump, in newton seconds: a body of 1 kg is 1 m/s faster after 1. |
| [`kick_at`](#kick_at) | The same at a point, given by the way from the place of the entity to it. |
| [`twist`](#twist) | Turns it for the whole tick, in newton metres around the axes of the world. |

### push

```rust
fn push(&mut self, force: Vec3)
```

Pushes it for the whole tick, in newtons. Do it in every tick for something that goes
on, like an engine.

**Parameters**

- `force`: `Vec3`

### push_at

```rust
fn push_at(&mut self, force: Vec3, way: Vec3)
```

The same at a point, given by the way from the place of the entity to it. It also turns
the body.

**Parameters**

- `force`: `Vec3`
- `way`: `Vec3`

### kick

```rust
fn kick(&mut self, impulse: Vec3)
```

Pushes it once and at once, like a hit or a jump, in newton seconds: a body of 1 kg is 1
m/s faster after 1.

**Parameters**

- `impulse`: `Vec3`

### kick_at

```rust
fn kick_at(&mut self, impulse: Vec3, way: Vec3)
```

The same at a point, given by the way from the place of the entity to it.

**Parameters**

- `impulse`: `Vec3`
- `way`: `Vec3`

### twist

```rust
fn twist(&mut self, torque: Vec3)
```

Turns it for the whole tick, in newton metres around the axes of the world.

**Parameters**

- `torque`: `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
