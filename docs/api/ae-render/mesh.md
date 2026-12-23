---
title: "Mesh"
description: "A shape made of triangles."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# Mesh

```rust
use astra_engine_client::prelude::*;
```

A shape made of triangles.

## Fields

### vertices

[`Vec<Vertex>`](vertex.md)

The corners, shared by all primitives.

### primitives

[`Vec<Primitive>`](primitive.md)

The parts.

## Functions

### cuboid

```rust
fn cuboid(size: Vec3, material: MaterialId) -> Self
```

A box around the origin.

**Parameters**

- `size`: `Vec3`
- `material`: [`MaterialId`](materialid.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
