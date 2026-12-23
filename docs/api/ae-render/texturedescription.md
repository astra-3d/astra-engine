---
title: "TextureDescription"
description: "A texture that lives for one frame, at the size of the screen."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/graph/mod.rs"
generated: true
---

# TextureDescription

```rust
use astra_engine_client::render::TextureDescription;
```

A texture that lives for one frame, at the size of the screen.

Its content is undefined until a pass of the same frame clears or fills it.

## Fields

### format

`TextureFormat`

The format of a texel.

### usage

`TextureUsages`

Everything the passes do with it.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
