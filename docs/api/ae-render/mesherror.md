---
title: "MeshError"
description: "Why a mesh was refused."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# MeshError

```rust
use astra_engine_client::render::MeshError;
```

Why a mesh was refused.

## Variants

### Empty

It has no triangles.

### IncompleteTriangle

The number of indices is not a multiple of three.

### IndexOutOfRange

An index points past the last vertex.

### NotFinite

A place is not a finite number.

### UnknownMaterial

It uses a material that the scene does not have.

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
