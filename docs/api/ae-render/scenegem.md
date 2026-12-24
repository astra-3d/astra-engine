---
title: "SceneGem"
description: "Draws entities that have a MeshInstance, seen by the entity with a Camera, in the light of the Sun and of all entities with a PointLight or a SpotLight."
kind: "gem"
package: "ae-render"
source: "crates/ae-render/src/scene/draw.rs"
generated: true
---

# SceneGem

```rust
use astra_engine_client::render::SceneGem;
```

Draws entities that have a [`MeshInstance`](meshinstance.md), seen by the entity
with a [`Camera`](../ae-look/camera.md), in the light of the [`Sun`](../ae-look/sun.md) and of all entities with a
[`PointLight`](../ae-look/pointlight.md) or a [`SpotLight`](../ae-look/spotlight.md).

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Gem`
