---
title: "Bone"
description: "A bone of a model, seen from its shape."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/pose.rs"
generated: true
---

# Bone

```rust
use astra_engine_client::render::Bone;
```

A bone of a model, seen from its shape.

## Fields

### node

`usize`

The node of the glTF file that moves it.

### bind

`Option<Affine3A>`

From the shape as it is drawn without a pose to the node. None for a part that is simply
fixed to the node, whose place in the file is the one to start from.

### bounds

`[Vec3; 2]`

The corners that hang on it.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
