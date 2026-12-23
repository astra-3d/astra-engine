---
title: "Rays"
description: "The directions in which the pixels of a picture look, for passes that cover the screen."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/view.rs"
generated: true
---

# Rays

```rust
use astra_engine_client::render::Rays;
```

The directions in which the pixels of a picture look, for passes that cover the screen.

`corner + across * x + down * y` is the way through a place of the picture that counts
from 0 to 1 from the top left. Something with depth `d` is `near / d` times this way from
the camera.

## Fields

### corner

`Vec3`

The way through the top left corner.

### across

`Vec3`

From there to the top right corner.

### down

`Vec3`

From there to the bottom left corner.

### near

`f32`

The distance in metres at which depth is 1.

## Traits

`Clone`, `Copy`, `Debug`
