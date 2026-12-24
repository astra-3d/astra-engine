---
title: "Material"
description: "How a surface looks."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/mod.rs"
generated: true
---

# Material

```rust
use astra_engine_client::prelude::*;
```

How a surface looks.

## Fields

### base_color

`[f32; 4]`

Linear red, green, blue and opacity, which only counts for a kind with holes.

### base_color_texture

[`Option<TextureId>`](textureid.md)

Multiplied with the base colour.

### roughness

`f32`

From 0 for a mirror to 1 for a dull surface.

### metallic

`f32`

1 for bare metal, 0 for everything else.

### roughness_metallic_texture

[`Option<TextureId>`](textureid.md)

Its green is multiplied with the roughness and its blue with the metal, as in glTF.

### normal_texture

[`Option<TextureId>`](textureid.md)

Bends the surface: red and green are the way to the right and up, as in glTF.

### normal_strength

`f32`

How much of that is seen.

### kind

[`KindId`](kindid.md)

What gives it its look. A kind of its own gets the other fields only as long as its shader
is not ready; it has the values of [`Scene::set_words`](scene.md#set_words).

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
