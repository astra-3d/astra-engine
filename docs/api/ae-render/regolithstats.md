---
title: "RegolithStats"
description: "What was drawn of Regolith meshes in one of the last frames."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/regolith.rs"
generated: true
---

# RegolithStats

```rust
use astra_engine_client::render::RegolithStats;
```

What was drawn of Regolith meshes in one of the last frames.

## Fields

### instances

`u32`

Instances in the view.

### whole

`u64`

The triangles that these have in their files.

### tested

`u32`

Cells that were looked at.

### cells

`u32`

Cells that were drawn.

### listed

`u32`

The triangles in these cells.

### triangles

`u32`

Triangles that were left for the graphics card, after those without a pixel were taken
out.

### grains

`u32`

How many of them are grains: leaves, twigs and whole plants far away.

### corners

`u32`

Corners that were put in place.

### hidden

`u32`

Cells, and whole things, that were left out because something is in front of them.

### pixels

`f32`

How many pixels a surface may be off. It is more than usual if too much is in the view.

### mesh_bytes

`u64`

Bytes on the GPU that hold the meshes, with [`Scene::set_regolith_budget`] as the limit.

[`Scene::set_regolith_budget`]: super::Scene::set_regolith_budget

### missing

`u64`

Bytes that still have to be loaded for what is seen.

### coarser

`f32`

How much coarser meshes are than they should be, as there is no room for more. 1 is
as they should be.

### frame_bytes

`u64`

Bytes on the GPU for what changes in each frame.

### is_settled

`bool`

Whether nothing is adapted any more. Until then the next picture of the same view can be
finer. Who only draws when something has changed should go on until this is so.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
