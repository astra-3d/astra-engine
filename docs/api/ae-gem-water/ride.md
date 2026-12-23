---
title: "Ride"
description: "How a ship lies on the water, from Waters::ride."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# Ride

```rust
use ae_gem_water::Ride;
```

How a ship lies on the water, from [`Waters::ride`](waters.md#ride).

## Fields

### height

`f32`

The height of the water under it, in metres above 0. Its origin goes there if that is
at its waterline.

### pitch

`f32`

How far the bow is up, in radians.

### roll

`f32`

How far it leans to the right, in radians.

### rotation

`Quat`

All of it as a rotation, with the heading.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
