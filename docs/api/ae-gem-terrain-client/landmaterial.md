---
title: "LandMaterial"
description: "The material of the land, in place of its plain colours."
kind: "resource"
package: "ae-gem-terrain-client"
source: "gems/terrain/client/src/lib.rs"
generated: true
---

# LandMaterial

```rust
use ae_gem_terrain_client::LandMaterial;
```

The material of the land, in place of its plain colours. Its kind sees how much there is of each
of the `LAYERS` in `at.layers_1` and `at.layers_2`, and coordinates in metres.

With the gem for materials that is a file with the node "Land":
`materials.shared(&mut scene, "materials/land.amaterial")`.

## Fields

### 0

[`Option<MaterialId>`](../ae-render/materialid.md)

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
