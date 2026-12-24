---
title: "ae-gem-terrain-client"
description: "Draws the land of ae-gem-terrain, and loads it around the camera."
source: "gems/terrain/client"
generated: true
---

# ae-gem-terrain-client

Draws land, and loads it around the camera.

```rust
use ae_gem_terrain_client::{Land, TerrainGem};
use astra_engine_client::prelude::*;

fn main() -> std::io::Result<()> {
    let land = Land::open("assets/land")?;
    App::new()
        .add_gem(ClientGem::default())
        .add_gem(TerrainGem::new(land))
        .run();
    Ok(())
}
```

Coarse pages of a wide area load first and stay, so there is ground wherever the camera
goes. Finer pages replace them as they arrive. [`Relief`](../ae-gem-terrain/relief.md) has the heights of all pages
that are loaded, for picking.

## Network

Nothing here replicates or persists.

It also has everything of [ae-gem-terrain](../ae-gem-terrain/index.md).

## Structs

| Name | What it is |
|---|---|
| [`LandMaterial`](landmaterial.md) | The material of the land, in place of its plain colours. |
| [`Terrain`](terrain.md) | The state of the land around the camera. |
| [`TerrainGem`](terraingem.md) | Draws land around the camera. |
| [`WetGround`](wetground.md) | Ground that is dark and shiny because waves have just been there. |
