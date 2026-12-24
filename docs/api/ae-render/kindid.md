---
title: "KindId"
description: "A kind of material of a Scene."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/kinds.rs"
generated: true
---

# KindId

```rust
use astra_engine_client::render::KindId;
```

A kind of material of a [`Scene`](scene.md). The default one is the plain one, which has no shader of
its own.

## Constants

### PLAIN

```rust
const PLAIN: Self = _;
```

The kind of a [`Material`](material.md) that has only a colour and textures.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `Hash`, `PartialEq`
