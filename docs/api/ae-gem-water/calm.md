---
title: "Calm"
description: "The water at a place without its waves."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/waters.rs"
generated: true
---

# Calm

```rust
use ae_gem_water::Calm;
```

The water at a place without its waves.

## Fields

### kind

[`Kind`](kind.md)

Which water it is.

### level

`f32`

Its height without waves, in metres above 0.

### depth

`f32`

From there down to the bottom, in metres. That of the sea is at most
[`BED_LOWEST`](index.md#bed_lowest).

### flow

`Vec3`

How fast it flows, in metres per second. Without the back and forth of waves.

### white

`f32`

How white rapids make it, from 0 to 1.

### slope

`[f32; 2]`

How the level changes along x and z.

### shallow

[`Shallow`](shallow.md)

What waves feel here.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
