---
title: "Rig"
description: "The bones of a model that can move."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/pose.rs"
generated: true
---

# Rig

```rust
use astra_engine_client::render::Rig;
```

The bones of a model that can move.

## Fields

### bones

[`Vec<Bone>`](bone.md)

At most [`Rig::MOST`](rig.md#most).

### shapes

`Vec<String>`

The names of the shapes that blend, such as a smile, in the order of their weights in
[`SceneBuffers::set_faces`](scenebuffers.md#set_faces).

## Constants

### MOST

```rust
const MOST: usize = 256;
```

The most bones that one model can have.

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
