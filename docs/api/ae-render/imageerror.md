---
title: "ImageError"
description: "Why an image was refused."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/scene/texture.rs"
generated: true
---

# ImageError

```rust
use astra_engine_client::render::ImageError;
```

Why an image was refused.

## Variants

### WrongLength

The number of pixels does not fit its size.

### WrongSize

It has no pixels, or a side of more than 8192.

### TooMany

The scene has 1024 textures, which is all there is room for.

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
