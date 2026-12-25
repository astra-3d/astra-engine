---
title: "View"
description: "What a camera sees."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/view.rs"
generated: true
---

# View

```rust
use astra_engine_client::render::View;
```

What a camera sees.

## Functions

| Name | What it does |
|---|---|
| [`of_frame`](#of_frame) | The view that the scene is drawn with in this frame, or none without a camera. |
| [`new`](#new) | The view of a camera on a screen of this size. |
| [`with_shade`](#with_shade) | The same view under something that takes sunlight away. |
| [`with_surroundings`](#with_surroundings) | The same view under a sky, and in haze. |
| [`rays`](#rays) | The directions in which its pixels look. |
| [`position`](#position) | Where the picture is taken from. |
| [`uniform`](#uniform) | The bytes of `View` in [`SCENE_WGSL`](index.md#scene_wgsl), which needs [`SHADE_WGSL`](index.md#shade_wgsl), for the uniform buffer of a pass of your own. |
| [`sees`](#sees) | Whether any part of a sphere may be in the picture. |
| [`pixels`](#pixels) | About how many pixels something of a length has at a place, so that work can be saved for what is small in the picture. |

### of_frame

```rust
fn of_frame(world: &World, size: [u32; 2]) -> Option<Self>
```

The view that the scene is drawn with in this frame, or none without a camera. Every
pass that draws into the scene uses it, so that all of them agree.

**Parameters**

- `world`: `&World`
- `size`: `[u32; 2]`

**Returns** `Option<Self>`

### new

```rust
fn new(
    camera: &Camera,
    (sector, transform): (Sector, &Transform),
    sun: &Sun,
    size: [u32; 2],
) -> Self
```

The view of a camera on a screen of this size.

**Parameters**

- `camera`: [`&Camera`](../ae-look/camera.md)
- `(sector, transform)`: [`(Sector, &Transform)`](../ae-world/sector.md)
- `sun`: [`&Sun`](../ae-look/sun.md)
- `size`: `[u32; 2]`

**Returns** `Self`

### with_shade

```rust
fn with_shade(self, shade: &SunShade) -> Self
```

The same view under something that takes sunlight away.

**Parameters**

- `shade`: [`&SunShade`](sunshade.md)

**Returns** `Self`

### with_surroundings

```rust
fn with_surroundings(self, around: &Surroundings) -> Self
```

The same view under a sky, and in haze.

**Parameters**

- `around`: [`&Surroundings`](surroundings.md)

**Returns** `Self`

### rays

```rust
fn rays(&self) -> Rays
```

The directions in which its pixels look.

**Returns** [`Rays`](rays.md)

### position

```rust
fn position(&self) -> Position
```

Where the picture is taken from.

**Returns** [`Position`](../ae-world/position.md)

### uniform

```rust
fn uniform(&self) -> &[u8]
```

The bytes of `View` in [`SCENE_WGSL`](index.md#scene_wgsl), which needs
[`SHADE_WGSL`](index.md#shade_wgsl), for the uniform buffer of a
pass of your own. Its places are relative to the middle of the camera's sector.

**Returns** `&[u8]`

### sees

```rust
fn sees(&self, sector: Sector, center: Vec3, radius: f32) -> bool
```

Whether any part of a sphere may be in the picture. The culling shader does the same.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `center`: `Vec3`
- `radius`: `f32`

**Returns** `bool`

### pixels

```rust
fn pixels(&self, sector: Sector, center: Vec3, length: f32) -> f32
```

About how many pixels something of a length has at a place, so that work can be saved for
what is small in the picture.

**Parameters**

- `sector`: [`Sector`](../ae-world/sector.md)
- `center`: `Vec3`
- `length`: `f32`

**Returns** `f32`

## Traits

`Clone`, `Copy`, `Debug`
