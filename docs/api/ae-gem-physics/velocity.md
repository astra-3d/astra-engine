---
title: "Velocity"
description: "How a body moves."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Velocity

```rust
use ae_gem_physics::Velocity;
```

How a body moves. Change it to give the body another speed at once.

## Fields

### linear

`Vec3`

Metres in a second, along the axes of the world.

### angular

`Vec3`

Radians in a second, around the axes of the world.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
