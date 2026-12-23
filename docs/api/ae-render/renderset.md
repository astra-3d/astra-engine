---
title: "RenderSet"
description: "The stages of Render."
kind: "systemset"
package: "ae-render"
source: "crates/ae-render/src/schedule.rs"
generated: true
---

# RenderSet

```rust
use astra_engine_client::render::RenderSet;
```

The stages of [`Render`](../ae-app/render.md). Without a device only the first runs.

## Variants

### Start

Creates the device when a window is there.

### Prepare

Copies what has changed in the world to the GPU.

### Draw

Records the render graph and shows the result.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
