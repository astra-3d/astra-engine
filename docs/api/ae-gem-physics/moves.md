---
title: "Moves"
description: "What moves a body."
kind: "enum"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Moves

```rust
use ae_gem_physics::Moves;
```

What moves a body.

## Variants

### Freely

Gravity, collisions and [`Pushes`](pushes.md).

### ByRules

Only whoever changes its [`Transform`](../ae-world/transform.md). It pushes others away and nothing stops it, like
a lift or a door.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
