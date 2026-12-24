---
title: "Track"
description: "How one joint moves."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motion.rs"
generated: true
---

# Track

```rust
use ae_gem_animation::Track;
```

How one joint moves.

## Fields

### still

[`Spot`](spot.md)

What stays the same. Of a place and a size that change, it is the middle.

### wide

`Vec3`

How far the place goes to each side of the middle.

### grows

`f32`

How far the size goes to each side of the middle.

### turn

`u32`

Where its turns are in a sample, or `u32::MAX` if it does not turn.

### place

`u32`

Where its places are in a sample, or `u32::MAX` if it does not move.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
