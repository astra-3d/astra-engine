---
title: "TextureId"
description: "A texture of a Scene."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# TextureId

```rust
use astra_engine_client::render::TextureId;
```

A texture of a [`Scene`](scene.md).

## Functions

### word

```rust
fn word(self) -> u32
```

Its number for [`Scene::set_words`](scene.md#set_words). 0 is a white texture.

**Returns** `u32`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`
