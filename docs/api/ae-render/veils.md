---
title: "Veils"
description: "What see-through surfaces are drawn with."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/veil.rs"
generated: true
---

# Veils

```rust
use astra_engine_client::render::Veils;
```

What see-through surfaces are drawn with. The textures are only there while something needs
them.

## Constants

### GROUP

```rust
const GROUP: u32 = 2;
```

The place of [`group`](veils.md#group) in the layouts of pipelines.

## Functions

### layout

```rust
fn layout(&self) -> &BindGroupLayout
```

The layout of [`group`](veils.md#group).

**Returns** `&BindGroupLayout`

### group

```rust
fn group(&self, gpu: &Gpu, is_behind: bool) -> BindGroup
```

What [`VEILS_WGSL`](index.md#veils_wgsl) reads, in this frame. Without `is_behind` it is as if there were no
see-through surfaces, for a pass before them.

**Parameters**

- `gpu`: [`&Gpu`](gpu.md)
- `is_behind`: `bool`

**Returns** `BindGroup`

## Traits

`Clone`, `Component`, `Resource`
