---
title: "PartOf"
description: "Makes the Collider of this entity belong to the Body of another one."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# PartOf

```rust
use ae_gem_physics::PartOf;
```

Makes the [`Collider`](collider.md) of this entity belong to the [`Body`](body.md) of another one. If the entity
has a body itself, this does nothing.

Physics moves only the entity with the body. Whoever adds this also moves this entity.

## Fields

### body

`Entity`

The entity with the body.

### place

`Vec3`

Where this entity is, seen from the body, in metres: the scale of the body is already in
it.

### turn

`Quat`

How it is turned, seen from the body.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
