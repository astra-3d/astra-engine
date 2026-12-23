---
title: "Vertex"
description: "A corner of a triangle."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# Vertex

```rust
use astra_engine_client::render::Vertex;
```

A corner of a triangle.

## Fields

### position

`[f32; 3]`

The place, in metres.

### normal

`[f32; 3]`

The direction the surface faces, of length 1.

### uv

`[f32; 2]`

The place in textures.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`, `Pod`, `Zeroable`
