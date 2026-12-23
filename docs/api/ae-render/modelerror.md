---
title: "ModelError"
description: "Why a model could not be used."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/scene/model.rs"
generated: true
---

# ModelError

```rust
use astra_engine_client::render::ModelError;
```

Why a model could not be used.

## Variants

### Read

The file cannot be read or breaks the rules of glTF.

- `Error`

### Unsupported

The file has something that is not supported.

- `&'static str`

### Damaged

The file is damaged.

- `&'static str`

### Mesh

The shape cannot be drawn.

- [`MeshError`](mesherror.md)

### Image

A texture cannot be used.

- [`ImageError`](imageerror.md)

## Traits

`Debug`, `Display`, `Error`
