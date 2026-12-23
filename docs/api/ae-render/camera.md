---
title: "Camera"
description: "Takes the picture, from the place of its Transform along its negative z axis."
kind: "component"
package: "ae-render"
source: "crates/ae-render/src/view.rs"
generated: true
---

# Camera

```rust
use astra_engine_client::prelude::*;
```

Takes the picture, from the place of its [`Transform`](../ae-world/transform.md) along its negative z axis.

## Fields

### fov_y

`f32`

The angle between the bottom and the top of the picture, in radians.

### near

`f32`

Anything closer is not drawn, in metres. There is no far limit.

## Functions

### ray

```rust
fn ray(&self, size: [u32; 2], pixel: [f32; 2]) -> Vec3
```

The direction in which a pixel of the picture is seen, relative to the camera. Turn
it by the camera's rotation to get one in the world. `pixel` counts from the top
left corner.

**Parameters**

- `size`: `[u32; 2]`
- `pixel`: `[f32; 2]`

**Returns** `Vec3`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
