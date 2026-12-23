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

### speed

```rust
fn speed(&self) -> Vec3
```

Its speed over the ground, without that of a lift or a ship on which it stands.

**Returns** `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
