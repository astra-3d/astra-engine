---
title: "WaterMesh"
description: "Triangles of a lake or a river."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/mesh.rs"
generated: true
---

# WaterMesh

```rust
use ae_gem_water::WaterMesh;
```

Triangles of a lake or a river.

## Fields

### sector

[`Sector`](../ae-world/sector.md)

Places are given from the middle of this sector.

### points

[`Vec<MeshPoint>`](meshpoint.md)

The points.

### triangles

`Vec<[u32; 3]>`

Three points each, counter-clockwise from above.

## Traits

`Clone`, `Debug`, `PartialEq`
