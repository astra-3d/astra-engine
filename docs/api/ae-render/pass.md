---
title: "Pass"
description: "A step of a frame."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/graph/mod.rs"
generated: true
---

# Pass

```rust
use astra_engine_client::prelude::*;
```

A step of a frame.

```rust
use ae_render::{Pass, RenderGraph, wgpu};

let mut graph = RenderGraph::new(wgpu::TextureFormat::Bgra8UnormSrgb);
let screen = graph.screen();
graph.add(
    Pass::new("sky")
        .writes(screen)
        .after("opaque")
        .run(|_world, cx| { /* record commands into cx.encoder */ }),
);
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A pass that does nothing yet. |
| [`reads`](#reads) | Reads a texture, so it runs after the passes that write it. |
| [`writes`](#writes) | Writes a texture, replacing its content or drawing over it. |
| [`after`](#after) | Runs after the pass with this name, if there is one. |
| [`before`](#before) | Runs before the pass with this name, if there is one. |
| [`always`](#always) | Runs even if nothing uses what it writes. |
| [`run`](#run) | Sets what the pass does. |

### new

```rust
fn new(name: &'static str) -> Self
```

A pass that does nothing yet. Names are unique and serve as points to attach to.

**Parameters**

- `name`: `&'static str`

**Returns** `Self`

### reads

```rust
fn reads(self, texture: TargetId) -> Self
```

Reads a texture, so it runs after the passes that write it.

**Parameters**

- `texture`: [`TargetId`](targetid.md)

**Returns** `Self`

### writes

```rust
fn writes(self, texture: TargetId) -> Self
```

Writes a texture, replacing its content or drawing over it. Passes that write the
same texture run in the order they were added.

**Parameters**

- `texture`: [`TargetId`](targetid.md)

**Returns** `Self`

### after

```rust
fn after(self, pass: &'static str) -> Self
```

Runs after the pass with this name, if there is one.

**Parameters**

- `pass`: `&'static str`

**Returns** `Self`

### before

```rust
fn before(self, pass: &'static str) -> Self
```

Runs before the pass with this name, if there is one.

**Parameters**

- `pass`: `&'static str`

**Returns** `Self`

### always

```rust
fn always(self) -> Self
```

Runs even if nothing uses what it writes. For passes that only fill buffers or read
pictures back.

**Returns** `Self`

### run

```rust
fn run(
    self,
    draw: impl Fn(&World, &mut PassContext<'_>) + Send + Sync + 'static,
) -> Self
```

Sets what the pass does.

**Parameters**

- `draw`: [`impl Fn(&World, &mut PassContext<'_>) + Send + Sync + 'static`](passcontext.md)

**Returns** `Self`
