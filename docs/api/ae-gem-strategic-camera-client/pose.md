---
title: "Pose"
description: "Where the camera looks, and from where."
kind: "struct"
package: "ae-gem-strategic-camera-client"
source: "gems/strategic-camera/client/src/lib.rs"
generated: true
---

# Pose

```rust
use ae_gem_strategic_camera_client::Pose;
```

Where the camera looks, and from where.

## Fields

### focus

[`Position`](../ae-world/position.md)

The place on the ground in the middle of the picture.

### distance

`f32`

Metres from the camera to the focus.

### yaw

`f32`

The direction it looks, turned around the vertical axis, in radians. At 0 it looks
along negative z.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
