---
title: "Water"
description: "The water at a place and a moment."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/waters.rs"
generated: true
---

# Water

```rust
use ae_gem_water::Water;
```

The water at a place and a moment.

## Fields

### kind

[`Kind`](kind.md)

Which water it is.

### height

`f32`

The height of its surface with waves, in metres above 0.

### normal

`Vec3`

Which way is up from the surface.

### flow

`Vec3`

How fast it flows, in metres per second. Without the back and forth of waves.

### depth

`f32`

How deep it is without waves, in metres.

### level

`f32`

Its height without waves.

### white

`f32`

How white rapids make it, from 0 to 1.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
