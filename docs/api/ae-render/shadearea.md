---
title: "ShadeArea"
description: "The part of the world that a SunShade is for."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/shade.rs"
generated: true
---

# ShadeArea

```rust
use astra_engine_client::render::ShadeArea;
```

The part of the world that a [`SunShade`](sunshade.md) is for.

## Fields

### center

[`Position`](../ae-world/position.md)

The middle, at the bottom of the layer that takes the light.

### thick

`f32`

The thickness of that layer in metres. Things in it get part of the shade, and things
over it none.

### spread

`f32`

How far the finest level goes from there to each side, in metres.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
