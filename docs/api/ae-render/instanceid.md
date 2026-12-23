---
title: "InstanceId"
description: "An instance of a Scene."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# InstanceId

```rust
use astra_engine_client::render::InstanceId;
```

An instance of a [`Scene`](scene.md). It is reused after the instance is removed.

## Functions

### slot

```rust
fn slot(self) -> u32
```

Its place in the GPU's list of instances.

**Returns** `u32`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`
