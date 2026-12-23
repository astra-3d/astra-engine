---
title: "HullPart"
description: "An upright part of a hull."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# HullPart

```rust
use ae_gem_water::HullPart;
```

An upright part of a hull. Water pushes it up as much as is under water of it.

## Fields

### bottom

`Vec3`

The middle of its bottom. The surface of calm water is at a height of 0, the front is
towards negative z.

### height

`f32`

How high it is, in metres.

### area

`f32`

How large it is seen from above, in square metres.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
