---
title: "Aim"
description: "Where a movement has to bring the body, such as the edge of a wall that it climbs."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/figure.rs"
generated: true
---

# Aim

```rust
use ae_gem_animation::Aim;
```

Where a movement has to bring the body, such as the edge of a wall that it climbs.

## Fields

### place

[`Position`](../ae-world/position.md)

The place in the world.

### facing

`Option<Vec3>`

Where it looks when it is there. None if that does not matter.

### by

`f32`

How much of the movement is done by then, from 0 to 1.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
