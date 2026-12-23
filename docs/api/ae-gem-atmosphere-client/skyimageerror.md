---
title: "SkyImageError"
description: "Why a picture of the sky was refused."
kind: "enum"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/skybox.rs"
generated: true
---

# SkyImageError

```rust
use ae_gem_atmosphere_client::SkyImageError;
```

Why a picture of the sky was refused.

## Variants

### WrongLength

The number of pixels does not fit the size.

### WrongSize

A panorama is twice as wide as high. The six faces of a cube are squares of the same
size, of at most 2,048 pixels.

### NotHdr

It is not a Radiance file (`.hdr`), or it is damaged.

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
