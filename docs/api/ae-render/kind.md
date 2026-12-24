---
title: "Kind"
description: "How everything of one kind of material gets its look."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/kinds.rs"
generated: true
---

# Kind

```rust
use astra_engine_client::render::Kind;
```

How everything of one kind of material gets its look.

## Fields

### name

`String`

What messages call it.

### wgsl

`Arc<str>`

WGSL with a function `surface(at: Pixel) -> Surface`, see [`SURFACE_WGSL`](index.md#surface_wgsl). It can call

- `own_number(at.material, word) -> f32`, `own_color(at.material, word) -> vec3f` and
  `own_texture(at.material, word) -> u32` for the words of
  [`Scene::set_words`](scene.md#set_words);
- `look_up(texture, uv) -> vec4f` for a texture.

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
