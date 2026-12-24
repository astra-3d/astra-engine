---
title: "Footing"
description: "How a Character stands."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/character.rs"
generated: true
---

# Footing

```rust
use ae_gem_physics::Footing;
```

How a [`Character`](character.md) stands. Only for reading.

## Functions

| Name | What it does |
|---|---|
| [`low`](#low) | How much lower than usual its head is, in metres: 0 as long as it does not crouch. |
| [`ground`](#ground) | What it stands on. |
| [`normal`](#normal) | The way out of the ground, or zero in the air. |
| [`bump`](#bump) | What it walked against in the last tick, where that was, the way out of it, and how fast it was. |
| [`speed`](#speed) | Its speed over the ground, without that of a lift or a ship on which it stands. |

### low

```rust
fn low(&self) -> f32
```

How much lower than usual its head is, in metres: 0 as long as it does not crouch.

**Returns** `f32`

### ground

```rust
fn ground(&self) -> Option<Entity>
```

What it stands on. Nothing in the air and on ground that is too steep.

**Returns** `Option<Entity>`

### normal

```rust
fn normal(&self) -> Vec3
```

The way out of the ground, or zero in the air.

**Returns** `Vec3`

### bump

```rust
fn bump(&self) -> Option<(Entity, Position, Vec3, f32)>
```

What it walked against in the last tick, where that was, the way out of it, and how fast it
was. Not the ground.

**Returns** [`Option<(Entity, Position, Vec3, f32)>`](../ae-world/position.md)

### speed

```rust
fn speed(&self) -> Vec3
```

Its speed over the ground, without that of a lift or a ship on which it stands.

**Returns** `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
