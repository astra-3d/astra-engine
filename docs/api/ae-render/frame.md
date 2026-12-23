---
title: "Frame"
description: "A picture to draw into, to be handed back with Frame::present."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/surface.rs"
generated: true
---

# Frame

```rust
use astra_engine_client::render::Frame;
```

A picture to draw into, to be handed back with [`Frame::present`](frame.md#present).

## Fields

### view

`TextureView`

The view to draw into.

### size

`[u32; 2]`

Width and height in pixels.

## Functions

### present

```rust
fn present(self, gpu: &Gpu)
```

Shows the picture. Submit the commands that draw it first.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
