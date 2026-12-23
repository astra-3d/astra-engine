---
title: "Triangles"
description: "The triangles of a Shape::Mesh."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Triangles

```rust
use ae_gem_physics::Triangles;
```

The triangles of a [`Shape::Mesh`](shape.md#mesh).

## Fields

### points

`Vec<Vec3>`

The corners.

### corners

`Vec<[u32; 3]>`

Three corners for each triangle, against the clock as seen from outside.

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
