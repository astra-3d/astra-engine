---
title: "WaitsForKinds"
description: "While this is there, each frame waits until the shaders of all kinds of materials are ready, and until all detail of Detail::Regolith meshes is there that earlier frames have asked for."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/draw.rs"
generated: true
---

# WaitsForKinds

```rust
use astra_engine_client::render::WaitsForKinds;
```

While this is there, each frame waits until the shaders of all kinds of materials are ready, and
until all detail of [`Detail::Regolith`](detail.md#regolith) meshes is there that earlier
frames have asked for. For tests and single pictures.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
