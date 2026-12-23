---
title: "SceneStartup"
description: "The part of RenderStartup that adds the passes and the depth texture of the scene."
kind: "systemset"
package: "ae-render"
source: "crates/ae-render/src/scene/draw.rs"
generated: true
---

# SceneStartup

```rust
use astra_engine_client::render::SceneStartup;
```

The part of [`RenderStartup`](renderstartup.md) that adds the passes and the depth texture of the scene.
What looks for them in the graph runs after it.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
