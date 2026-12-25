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
| [`reserve_poses`](#reserve_poses) | Makes room for the rows of bones, of 16 bytes each. |
| [`set_faces`](#set_faces) | Sends how much of each shape is seen on each face, in every frame in which that changes. |
| [`poses`](#poses) | The bones of all entities with [`Posed`](posed.md), as rows of matrices. |
| [`seen`](#seen) | The buffers with the `View`, the array of `Instance` and the ways to the sectors, as [`SCENE_WGSL`](index.md#scene_wgsl) describes them, for passes that look at instances. |
| [`cull`](#cull) | Records the culling: the GPU finds the visible instances and prepares the draws. |
| [`regolith_stats`](#regolith_stats) | What was drawn of Regolith meshes some frames ago. |
| [`draw`](#draw) | Records the draws that culling prepared. |
| [`draw_layouts`](#draw_layouts) | The groups of pipelines that draw the scene. |
| [`material_layout`](#material_layout) | For a pass that draws with materials of the scene, and not things: a group with the `materials` at 0 and their `material_words` at 1. |
| [`material_groups`](#material_groups) | The groups for [`material_layout`](scenebuffers.md#material_layout) and for the textures. |
| [`bytes_sent`](#bytes_sent) | Bytes of scene data sent to the GPU so far. |
| [`read_instance_counts`](#read_instance_counts) | Waits for the GPU and returns how many instances each draw had. |

### new

```rust
fn new(gpu: &Gpu, shade: &SunShade, shadow: &SunShadow, around: &Surroundings) -> Self
```

Empty buffers and the pipelines that fill them.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `shade`: [`&SunShade`](sunshade.md)
- `shadow`: [`&SunShadow`](sunshadow.md)
- `around`: [`&Surroundings`](surroundings.md)

**Returns** `Self`

### update

```rust
fn update(&mut self, gpu: &Gpu, scene: &mut Scene, (waits, size): (bool, [u32; 2]))
```

Sends what has changed in the scene since the last call. Sends nothing if nothing
has. It waits for the finest detail that is needed if it `waits`. `size` is that of the
next picture.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `scene`: [`&mut Scene`](scene.md)
- `(waits, size)`: `(bool, [u32; 2])`

### set_view

```rust
fn set_view(&self, gpu: &Gpu, view: &View)
```

Sets the view that the next [`cull`](scenebuffers.md#cull) and [`draw`](scenebuffers.md#draw) use.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `view`: [`&View`](view.md)

### reserve_poses

```rust
fn reserve_poses(&mut self, gpu: &Gpu, rows: u32)
```

Makes room for the rows of bones, of 16 bytes each. What was there may be gone after it.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `rows`: `u32`

### set_faces

```rust
fn set_faces(&mut self, gpu: &Gpu, words: &[u32])
```

Sends how much of each shape is seen on each face, in every frame in which that changes.

The first word is not used. A face has the two words of [`Scene::shape_head`](scene.md#shape_head), and then a
decimal number for each of [`Rig::shapes`](rig.md#shapes). The third word in front of
the bones, see [`Posed`](posed.md), has the place of the first of these numbers times
4, or less than 4 for one without a face.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `words`: `&[u32]`

### poses

```rust
fn poses(&self) -> &Buffer
```

The bones of all entities with [`Posed`](posed.md), as rows of matrices. A gem for
animation fills it before [`OPAQUE_PASS`](index.md#opaque_pass).

**Returns** `&Buffer`

### seen

```rust
fn seen(&self) -> [&Buffer; 3]
```

The buffers with the `View`, the array of `Instance` and the ways to the sectors, as
[`SCENE_WGSL`](index.md#scene_wgsl) describes them, for passes that look at instances. Others may be there in
the next frame.

**Returns** `[&Buffer; 3]`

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

### regolith_stats

```rust
fn regolith_stats(&self) -> RegolithStats
```

What was drawn of Regolith meshes some frames ago.

**Returns** [`RegolithStats`](regolithstats.md)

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

### material_layout

```rust
fn material_layout(&self) -> &BindGroupLayout
```

For a pass that draws with materials of the scene, and not things: a group with the
`materials` at 0 and their `material_words` at 1. Its shader gets the textures from the
second of [`draw_layouts`](scenebuffers.md#draw_layouts).

**Returns** `&BindGroupLayout`

### material_groups

```rust
fn material_groups(&self, gpu: &Gpu) -> Option<[BindGroup; 2]>
```

The groups for [`material_layout`](scenebuffers.md#material_layout) and for the textures. They are
only right for this frame. None before anything was sent.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)

**Returns** `Option<[BindGroup; 2]>`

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
