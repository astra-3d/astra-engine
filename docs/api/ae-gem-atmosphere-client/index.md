---
title: "ae-gem-atmosphere-client"
description: "A gem with sky, sun and haze."
source: "gems/atmosphere/client"
generated: true
---

# ae-gem-atmosphere-client

Sky, sun and haze, computed from what air does to light.

```rust
use ae_gem_atmosphere_client::{Atmosphere, AtmosphereGem, sun_direction};
use astra_engine_client::prelude::*;

fn evening(mut sun: ResMut<Sun>) {
    sun.direction = sun_direction(18.5, 45.0, 15.0);
}

App::new()
    .add_gem(ClientGem::default())
    .add_gem(AtmosphereGem)
    .add_systems(Startup, evening)
    .run();
```

The game moves `Sun::direction`, and this gem sets the other values of the [`Sun`](../ae-render/sun.md) from
it: the colour of the sun and the light of the sky. By [`Atmosphere::adapt`](atmosphere.md#adapt) it also sets
`Look::exposure`, as eyes get used to the dark.

## Network

Nothing here replicates or persists. A game that wants the same time of day for everyone
sends the time and calls [`sun_direction`](index.md#sun_direction) with it.

## Structs

| Name | What it is |
|---|---|
| [`AirLight`](airlight.md) | The part of `RenderSet::Prepare` that sets the [`Sun`](../ae-render/sun.md) and the exposure. |
| [`AirOnGpu`](airongpu.md) | What this gem computes for each frame, for passes of other gems. |
| [`AirStartup`](airstartup.md) | The part of `RenderStartup` that creates [`AirOnGpu`](airongpu.md). |
| [`Atmosphere`](atmosphere.md) | What the air is like. |
| [`AtmosphereGem`](atmospheregem.md) | Adds sky, sun and haze. |
| [`ClearLight`](clearlight.md) | The light of the sun and the sky at the ground, if there were no clouds. |
| [`Skybox`](skybox.md) | A picture around the world. |
| [`SkyCover`](skycover.md) | What hides the sky in reflections, such as clouds. |
| [`SkyImage`](skyimage.md) | The faces of a cube, as the GPU takes them, with all smaller versions. |

## Enums

| Name | What it is |
|---|---|
| [`SkyboxPlace`](skyboxplace.md) | Where a [`Skybox`](skybox.md) is. |
| [`SkyImageError`](skyimageerror.md) | Why a picture of the sky was refused. |

## Functions

### sun_direction

```rust
fn sun_direction(hour: f32, latitude: f32, season: f32) -> Vec3
```

The direction to the sun, for `Sun::direction`.

- `hour` goes from 0 to 24, and at 12 the sun is highest.
- `latitude` in degrees: 0 at the equator, and 90 at the north pole.
- `season` in degrees: 23.4 is midsummer in the north, 0 spring and autumn, and -23.4
  midwinter.

East is along x, and north against z.

**Parameters**

- `hour`: `f32`
- `latitude`: `f32`
- `season`: `f32`

**Returns** `Vec3`

## Constants

### AIR_PASS

```rust
const AIR_PASS: &str = "air";
```

The name of the pass that computes the sky and the haze.

### AIR_WGSL

```rust
const AIR_WGSL: [Wgsl; 3] = _;
```

The shader parts for reading [`AirOnGpu`](airongpu.md), which is bind group 0.

They have `air`, with the camera and the sun, `sky_light` for the light from a direction,
`sky_light_below` for the same as seen from the ground and under clouds, for reflections,
`sky_light_below_blurred` for its average around a direction, `sky_light_from` for the same
as seen from a place on the water, `sun_at` for the colour of the sun at a height, and `haze_before` for the haze in front of
something.

### SKY_PASS

```rust
const SKY_PASS: &str = "sky";
```

The name of the pass that draws them. What is seen through the air and is not solid, like
clouds, comes after it.
