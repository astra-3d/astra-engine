---
title: "ManyId"
description: "Instances that were added together, see Scene::add_many."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# ManyId

```rust
use astra_engine_client::render::ManyId;
```

Instances that were added together, see [`Scene::add_many`](scene.md#add_many). It cannot be copied, as it is used
up when they are removed.

## Traits

`Debug`, `Eq`, `Hash`, `PartialEq`
