---
title: "ae-gem-water-client"
description: "Draws the sea of ae-gem-water, with the light of the sun and the sky on it."
source: "gems/water/client"
generated: true
---

# ae-gem-water-client

Draws the [`Sea`](../ae-gem-water/sea.md), lakes and rivers, with the light of the sun and the sky on it.

```rust
use ae_gem_atmosphere_client::AtmosphereGem;
use ae_gem_water_client::{Sea, WaterGem, WaterViewGem};
use astra_engine_client::prelude::*;

fn storm(mut sea: ResMut<Sea>) {
    sea.wind = [20.0, 9.0];
}

App::new()
    .add_gem(ClientGem::default())
    .add_gem(AtmosphereGem)
    .add_gem(WaterGem)
    .add_gem(WaterViewGem)
    .add_systems(Startup, storm)
    .run();
```

Waves that are too small for a pixel become roughness, and nothing depends on earlier
frames. So water that is far away gets calm and does not glitter in single pixels.

## Network

Nothing here replicates or persists. For the same waves everywhere, a client sets
[`SeaTime`](seatime.md) to the time of the server, and [`Sea`](../ae-gem-water/sea.md) to its sea.

It also has everything of [ae-gem-water](../ae-gem-water/index.md).

## Structs

| Name | What it is |
|---|---|
| [`KeepsWaterOut`](keepswaterout.md) | Keeps water out of a boat that is open at the top. |
| [`OwnLook`](ownlook.md) | How a lake or a river looks, if it is not as [`WaterLook`](waterlook.md) says. |
| [`SeaTime`](seatime.md) | How long the waves have run. |
| [`Trail`](trail.md) | Where an entity with a [`Wake`](wake.md) has been. |
| [`Wake`](wake.md) | Leaves a wake on the water: for ships, boats, swimmers and all that moves through it. |
| [`WaterLook`](waterlook.md) | The light that comes out of the water. |
| [`WaterViewGem`](waterviewgem.md) | Draws the [`Sea`](../ae-gem-water/sea.md) of the [`WaterGem`](../ae-gem-water/watergem.md). |

## Constants

### UNDER_PASS

```rust
const UNDER_PASS: &str = "under water";
```

After clouds, this pass draws spray above water or the view under water.

### WATER_PASS

```rust
const WATER_PASS: &str = "water";
```

The name of the pass that draws water. It comes after the land and before the sky, so that
haze and clouds cover it.
