---
title: "Layers"
description: "Which colliders meet: both have to be in a layer that the other one looks at."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Layers

```rust
use ae_gem_physics::Layers;
```

Which colliders meet: both have to be in a layer that the other one looks at.

## Fields

### own

`u32`

The layers that it is in, one for each bit.

### meets

`u32`

The layers that it meets.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
