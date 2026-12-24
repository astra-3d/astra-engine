---
title: "Posed"
description: "Where the bones of an entity are in SceneBuffers::poses, for an entity whose mesh has a Rig."
kind: "component"
package: "ae-render"
source: "crates/ae-render/src/scene/pose.rs"
generated: true
---

# Posed

```rust
use astra_engine_client::render::Posed;
```

Where the bones of an entity are in [`SceneBuffers::poses`](scenebuffers.md#poses), for
an entity whose mesh has a [`Rig`](rig.md). Without it, it is drawn as in its file.

It is the place of the first row. Each bone has three rows of a matrix that moves corners of
the shape. In front of the first, a gem that fills it writes [`Scene::skin_way`] of the mesh.

[`Scene::skin_way`]: super::Scene::skin_way

## Fields

### 0

`u32`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Eq`, `PartialEq`
