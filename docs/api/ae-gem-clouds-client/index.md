---
title: "ae-gem-clouds-client"
description: "A gem with volumetric clouds, weather and cloud shadows."
source: "gems/clouds/client"
generated: true
---

# ae-gem-clouds-client

Clouds with a volume: seen from the ground, from above and from within, with their
shade on the land, shafts of light in the haze, and their image in water.

```rust
use ae_gem_atmosphere_client::AtmosphereGem;
use ae_gem_clouds_client::{CloudGem, Clouds};
use astra_engine_client::prelude::*;

fn weather(mut clouds: ResMut<Clouds>) {
    *clouds = Clouds::CUMULONIMBUS;
}

App::new()
    .add_gem(ClientGem::default())
    .add_gem(AtmosphereGem)
    .add_gem(CloudGem::default())
    .add_systems(Startup, weather)
    .run();
```

[`Clouds`](clouds.md) is the weather. Change it at any time and as often as you like. To go from one
weather to another, set it to [`Clouds::blend`](clouds.md#blend) of both in every frame for a minute or so.
[`CloudMap`](cloudmap.md) paints clouds where a level needs them.

## Network

Nothing here replicates or persists. For the same sky everywhere, a game sends
[`Clouds`](clouds.md) when the weather changes, and [`CloudDrift`](clouddrift.md) now and then.

## Structs

| Name | What it is |
|---|---|
| [`CloudDrift`](clouddrift.md) | How far the wind has carried the clouds. |
| [`CloudGem`](cloudgem.md) | Adds clouds. |
| [`CloudMap`](cloudmap.md) | Paints the weather of a part of the world. |
| [`Clouds`](clouds.md) | The weather. |
| [`HighClouds`](highclouds.md) | A thin layer of clouds high up. |

## Enums

| Name | What it is |
|---|---|
| [`CloudQuality`](cloudquality.md) | How much work goes into clouds. |
