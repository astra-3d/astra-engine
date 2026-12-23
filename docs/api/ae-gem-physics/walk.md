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

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
