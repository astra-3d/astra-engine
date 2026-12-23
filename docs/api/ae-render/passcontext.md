---
title: "PassContext"
description: "What a running pass has at hand."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/graph/mod.rs"
generated: true
---

# PassContext

```rust
use astra_engine_client::render::PassContext;
```

What a running pass has at hand.

## Fields

### gpu

[`&'a Gpu`](gpu.md)

The device and queue.

### encoder

`&'a mut CommandEncoder`

Records the pass's commands.

### size

`[u32; 2]`

Width and height of the screen in pixels.

## Functions

### timing

```rust
fn timing(&self) -> Option<RenderPassTimestampWrites<'a>>
```

For the `timestamp_writes` of the render pass that does the work, so that
[`RenderGraph::times`](rendergraph.md#times) knows this pass. Use it for one render pass or compute pass.

**Returns** `Option<RenderPassTimestampWrites<'a>>`

### compute_timing

```rust
fn compute_timing(&self) -> Option<ComputePassTimestampWrites<'a>>
```

Like [`timing`](passcontext.md#timing), for a compute pass.

**Returns** `Option<ComputePassTimestampWrites<'a>>`

### view

```rust
fn view(&self, texture: TargetId) -> &TextureView
```

The view of a texture that the pass has declared.

#### Panics

If no pass of this frame has declared it.

**Parameters**

- `texture`: [`TargetId`](targetid.md)

**Returns** `&TextureView`
