---
title: "MaterialId"
description: "A material of a Scene."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# MaterialId

```rust
use astra_engine_client::render::MaterialId;
```

A material of a [`Scene`](scene.md). The default one is white.

## Functions

### word

```rust
fn word(self) -> u32
```

Its number, with which a shader finds its words. So one material can have what others read.

**Returns** `u32`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
