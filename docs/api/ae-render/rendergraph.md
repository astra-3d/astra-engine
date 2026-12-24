---
title: "RenderGraph"
description: "The passes of a frame."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/graph/mod.rs"
generated: true
---

# RenderGraph

```rust
use astra_engine_client::prelude::*;
```

The passes of a frame.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A graph without passes that draws to a screen of this format. |
| [`screen`](#screen) | The picture that the frame is for: the window, or a texture in tests and tools. |
| [`screen_format`](#screen_format) | The format of the screen. |
| [`texture`](#texture) | Declares a texture that passes can write and read. |
| [`find`](#find) | The texture with this name, declared by any gem. |
| [`add`](#add) | Adds a pass. |
| [`record`](#record) | Records all passes that are needed. |
| [`time_passes`](#time_passes) | Measures from now on how long the GPU needs for each pass. |
| [`times`](#times) | When each pass of the last recorded frame began and ended on the GPU, in milliseconds after the first one. |
| [`worked`](#worked) | The passes that did something in the last recorded frame, in order, after [`time_passes`](rendergraph.md#time_passes). |

### new

```rust
fn new(screen_format: TextureFormat) -> Self
```

A graph without passes that draws to a screen of this format.

**Parameters**

- `screen_format`: `TextureFormat`

**Returns** `Self`

### screen

```rust
fn screen(&self) -> TargetId
```

The picture that the frame is for: the window, or a texture in tests and tools.

**Returns** [`TargetId`](targetid.md)

### screen_format

```rust
fn screen_format(&self) -> TextureFormat
```

The format of the screen.

**Returns** `TextureFormat`

### texture

```rust
fn texture(&mut self, name: &'static str, description: TextureDescription) -> TargetId
```

Declares a texture that passes can write and read.

**Parameters**

- `name`: `&'static str`
- `description`: [`TextureDescription`](texturedescription.md)

**Returns** [`TargetId`](targetid.md)

### find

```rust
fn find(&self, name: &str) -> Option<TargetId>
```

The texture with this name, declared by any gem.

**Parameters**

- `name`: `&str`

**Returns** [`Option<TargetId>`](targetid.md)

### add

```rust
fn add(&mut self, pass: Pass) -> &mut Self
```

Adds a pass.

**Parameters**

- `pass`: [`Pass`](pass.md)

**Returns** `&mut Self`

### record

```rust
fn record(
    &mut self,
    world: &World,
    gpu: &Gpu,
    encoder: &mut CommandEncoder,
    screen: &TextureView,
    size: [u32; 2],
) -> Result<(), GraphError>
```

Records all passes that are needed. `screen` has the graph's format and `size`.

#### Errors

Fails if the passes cannot be put in order.

**Parameters**

- `world`: `&World`
- `gpu`: [`&Gpu`](gpu.md)
- `encoder`: `&mut CommandEncoder`
- `screen`: `&TextureView`
- `size`: `[u32; 2]`

**Returns** [`Result<(), GraphError>`](grapherror.md)

### time_passes

```rust
fn time_passes(&mut self, gpu: &Gpu) -> bool
```

Measures from now on how long the GPU needs for each pass. For benchmarks and tools.
Returns false where the device cannot do that; [`worked`](rendergraph.md#worked) is known anyway.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `bool`

### times

```rust
fn times(&self, gpu: &Gpu) -> Vec<(&'static str, [f64; 2])>
```

When each pass of the last recorded frame began and ended on the GPU, in
milliseconds after the first one. Passes can overlap. Those that do not use
[`PassContext::timing`](passcontext.md#timing) in this frame are missing. The frame has to be submitted. This
waits for the GPU, so it is not for play.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `Vec<(&'static str, [f64; 2])>`

### worked

```rust
fn worked(&self) -> Vec<&'static str>
```

The passes that did something in the last recorded frame, in order, after
[`time_passes`](rendergraph.md#time_passes). It needs no clock, so it is right on every device,
while [`times`](rendergraph.md#times) leaves out what a coarse clock does not see.

**Returns** `Vec<&'static str>`

## Traits

`Component`, `Resource`
