---
title: "Forces"
description: "What water does to a hull, and gravity."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# Forces

```rust
use ae_gem_water::Forces;
```

What water does to a hull, and gravity.

## Fields

### force

`Vec3`

In newtons, at [`Hull::balance`](hull.md#balance). With gravity.

### torque

`Vec3`

In newton metres.

### wet

`f32`

How much of the hull is under water, from 0 to 1.

### mass

`f32`

The mass with the water that moves along, in kilograms. A physics engine should use it
instead of the mass, or very light things shake.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
