---
title: "WetGround"
description: "Ground that is dark and shiny because waves have just been there."
kind: "resource"
package: "ae-gem-terrain-client"
source: "gems/terrain/client/src/lib.rs"
generated: true
---

# WetGround

```rust
use ae_gem_terrain_client::WetGround;
```

Ground that is dark and shiny because waves have just been there.

This gem does not know any water, so the project says how high waves reach. By default
nothing is wet.

## Fields

### level

`f32`

The height of the water at rest, in metres above 0.

### reach

`f32`

How much higher the ground gets wet, in metres. With 0, none is wet.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
