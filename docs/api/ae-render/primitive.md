---
title: "Primitive"
description: "The part of a mesh that has one material."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# Primitive

```rust
use astra_engine_client::render::Primitive;
```

The part of a mesh that has one material.

## Fields

### indices

`Vec<u32>`

Three vertices per triangle, counter-clockwise seen from the front.

### material

[`MaterialId`](materialid.md)

How it looks.

## Traits

`Clone`, `Debug`, `PartialEq`
