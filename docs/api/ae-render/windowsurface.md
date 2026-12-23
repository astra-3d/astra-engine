---
title: "WindowSurface"
description: "The chain of pictures that a window shows."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/surface.rs"
generated: true
---

# WindowSurface

```rust
use astra_engine_client::render::WindowSurface;
```

The chain of pictures that a window shows.

Handles resizing, minimised windows and lost surfaces. Drawing is linear: the view of a
frame encodes to sRGB when it is written.

## Functions

### open

```rust
fn open<W>(window: W) -> Result<(Gpu, Self), GpuError>
where
    W: WindowHandle + HasDisplayHandle + Clone + Debug + 'static
```

Creates the device and a surface for `window`, which is a shared handle.

#### Errors

Fails if no suitable GPU can draw to the window.

**Parameters**

- `window`: `W`

**Returns** [`Result<(Gpu, Self), GpuError>`](gpu.md)

### format

```rust
fn format(&self) -> TextureFormat
```

The format that frames are drawn in.

**Returns** `TextureFormat`

### frame

```rust
fn frame(&mut self, gpu: &Gpu, size: [u32; 2]) -> Option<Frame>
```

The next picture for a window of this size, or `None` if there is nothing to draw
into now, for example because the window is hidden.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `size`: `[u32; 2]`

**Returns** [`Option<Frame>`](frame.md)

## Traits

`Component`, `Resource`
