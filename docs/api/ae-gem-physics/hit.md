---
title: "Hit"
description: "What a ray has met."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/physics.rs"
generated: true
---

# Hit

```rust
use ae_gem_physics::Hit;
```

What a ray has met.

## Fields

### entity

`Entity`

The entity with the collider.

### place

[`Position`](../ae-world/position.md)

Where.

### normal

`Vec3`

The way out of its surface. Zero if the ray began inside.

### distance

`f32`

How far away, in metres.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
