---
title: "MeshPoint"
description: "A point of the surface at rest, with all that waves and light need there."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/mesh.rs"
generated: true
---

# MeshPoint

```rust
use ae_gem_water::MeshPoint;
```

A point of the surface at rest, with all that waves and light need there.

## Fields

### place

`Vec3`

The place without waves, in metres from the middle of [`WaterMesh::sector`](watermesh.md#sector).

### depth

`f32`

How deep the water is, in metres.

### calm

`f32`

The depth that waves feel, and the longest wave divided by 2π. For `held` in
[`SHALLOW_WGSL`](index.md#shallow_wgsl).

### reach

`f32`

See [`Shallow::reach`](shallow.md#reach).

### away

`f32`

Metres to the bank.

### flow

`Vec2`

The current along x and z, in metres per second.

### white

`f32`

How white rapids make it, from 0 to 1.

### share

`f32`

How much of a river is left where it is in another water, from 0 to 1. Always 1 for a
lake.

### along

`f32`

Metres along a river from its source. 0 for a lake.

### spacing

`f32`

The greatest way to a point next to it, in metres. Waves shorter than twice that cannot
be shown.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
