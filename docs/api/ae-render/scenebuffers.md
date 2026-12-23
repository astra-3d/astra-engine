---
title: "SceneBuffers"
description: "The GPU's copy of a Scene, and the lists that culling writes."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/buffers.rs"
generated: true
---

# SceneBuffers

```rust
use astra_engine_client::render::SceneBuffers;
```

The GPU's copy of a [`Scene`](scene.md), and the lists that culling writes.

## Constants

### VERTEX_BUFFERS

```rust
const VERTEX_BUFFERS: [VertexBufferLayout<'static>; 2] = _;
```

The vertices, and for each instance its slot and material.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Empty buffers and the pipelines that fill them. |
| [`update`](#update) | Sends what has changed in the scene since the last call. |
| [`set_view`](#set_view) | Sets the view that the next [`cull`](scenebuffers.md#cull) and [`draw`](scenebuffers.md#draw) use. |
| [`cull`](#cull) | Records the culling: the GPU finds the visible instances and prepares the draws. |
| [`draw`](#draw) | Records the draws that culling prepared. |
| [`draw_layouts`](#draw_layouts) | The groups of pipelines that draw the scene. |
| [`bytes_sent`](#bytes_sent) | Bytes of scene data sent to the GPU so far. |
| [`read_instance_counts`](#read_instance_counts) | Waits for the GPU and returns how many instances each draw had. |

### new

```rust
fn new(gpu: &Gpu, shade: &SunShade) -> Self
```

Empty buffers and the pipelines that fill them.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `shade`: [`&SunShade`](sunshade.md)

**Returns** `Self`

### update

```rust
fn update(&mut self, gpu: &Gpu, scene: &mut Scene)
```

Sends what has changed in the scene since the last call. Sends nothing if nothing
has.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `scene`: [`&mut Scene`](scene.md)

### set_view

```rust
fn set_view(&self, gpu: &Gpu, view: &View)
```

Sets the view that the next [`cull`](scenebuffers.md#cull) and [`draw`](scenebuffers.md#draw) use.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `view`: [`&View`](view.md)

### cull

```rust
fn cull(
    &self,
    encoder: &mut CommandEncoder,
    timing: Option<ComputePassTimestampWrites<'_>>,
)
```

Records the culling: the GPU finds the visible instances and prepares the draws.

**Parameters**

- `encoder`: `&mut CommandEncoder`
- `timing`: `Option<ComputePassTimestampWrites<'_>>`

### draw

```rust
fn draw(&self, pass: &mut RenderPass<'_>)
```

Records the draws that culling prepared. The pass has a pipeline made with
[`draw_layouts`](scenebuffers.md#draw_layouts) and [`VERTEX_BUFFERS`](scenebuffers.md#vertex_buffers).

**Parameters**

- `pass`: `&mut RenderPass<'_>`

### draw_layouts

```rust
fn draw_layouts(&self) -> [&BindGroupLayout; 2]
```

The groups of pipelines that draw the scene. 0 has the view, the instances, the
materials and the sectors, 1 has the sampler and the textures.

**Returns** `[&BindGroupLayout; 2]`

### bytes_sent

```rust
fn bytes_sent(&self) -> u64
```

Bytes of scene data sent to the GPU so far. The view and the 8 bytes for each sector
that go with it every frame are not included.

**Returns** `u64`

### read_instance_counts

```rust
fn read_instance_counts(&self, gpu: &Gpu) -> Vec<u32>
```

Waits for the GPU and returns how many instances each draw had. For tests and
tools.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `Vec<u32>`

## Traits

`Component`, `Resource`
