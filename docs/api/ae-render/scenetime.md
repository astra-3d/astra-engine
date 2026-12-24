---
title: "SceneTime"
description: "How long the scene has been shown, which materials that move go by."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/draw.rs"
generated: true
---

# SceneTime

```rust
use astra_engine_client::render::SceneTime;
```

How long the scene has been shown, which materials that move go by. It stands still while the
game does.

## Fields

### now

`Duration`

It can be set, to show a certain moment.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
