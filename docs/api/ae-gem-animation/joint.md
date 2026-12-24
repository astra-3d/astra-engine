---
title: "Joint"
description: "A joint of a skeleton."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motions.rs"
generated: true
---

# Joint

```rust
use ae_gem_animation::Joint;
```

A joint of a skeleton.

## Fields

### name

`String`

Its name in the file.

### node

`usize`

The number of its node in the file.

### parent

`Option<usize>`

The joint above. It comes earlier in the list.

### rest

[`Spot`](spot.md)

Where it is without a movement.

## Traits

`Clone`, `Debug`, `PartialEq`
