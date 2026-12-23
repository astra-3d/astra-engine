---
title: "SkyCover"
description: "What hides the sky in reflections, such as clouds."
kind: "resource"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/draw.rs"
generated: true
---

# SkyCover

```rust
use ae_gem_atmosphere_client::SkyCover;
```

What hides the sky in reflections, such as clouds.

This gem does not know what it is. A gem says with [`height`](skycover.md#height) that there is
something, draws it in a pass before [`AIR_PASS`](index.md#air_pass) and calls [`changed`](skycover.md#changed).
`sky_light_below` and the functions like it then show it in front of the clear sky.

## Fields

### map

`TextureView`

Light, and in alpha what gets through from the sky behind. A render target and storage
texture of the format [`FORMAT`](skycover.md#format), [`SIZE`](skycover.md#size) texels wide and
high. `disc_way` in [`AIR_WGSL`](index.md#air_wgsl) says which direction a texel shows.

### height

`Option<f32>`

How high over the ground these things are, in metres. Water at other places sees them
at other places of the sky. Without it nothing hides the sky.

## Constants

### FORMAT

```rust
const FORMAT: TextureFormat = wgpu::TextureFormat::Rgba16Float;
```

The format of the map.

### SIZE

```rust
const SIZE: u32 = 384;
```

Width and height of the map in texels.

## Functions

### eye

```rust
fn eye(camera: Position) -> Position
```

Where the map is seen from: as far under the ground as the camera is over it. A level
mirror shows the same as an eye there would see through the ground.

**Parameters**

- `camera`: [`Position`](../ae-world/position.md)

**Returns** [`Position`](../ae-world/position.md)

### changed

```rust
fn changed(&self)
```

Says that the map has new content in this frame.

## Traits

`Component`, `Resource`
