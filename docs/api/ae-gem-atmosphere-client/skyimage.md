---
title: "SkyImage"
description: "The faces of a cube, as the GPU takes them, with all smaller versions."
kind: "struct"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/skybox.rs"
generated: true
---

# SkyImage

```rust
use ae_gem_atmosphere_client::SkyImage;
```

The faces of a cube, as the GPU takes them, with all smaller versions.

## Functions

### from_panorama

```rust
fn from_panorama(size: [u32; 2], pixels: &[[f32; 3]]) -> Result<Self, SkyImageError>
```

A panorama, as cameras and most tools make them: row by row from the top, twice as
wide as high, with linear light. Its middle looks north, against z.

#### Errors

If the size or the number of pixels is wrong.

**Parameters**

- `size`: `[u32; 2]`
- `pixels`: `&[[f32; 3]]`

**Returns** [`Result<Self, SkyImageError>`](skyimageerror.md)

### from_hdr

```rust
fn from_hdr(file: &[u8]) -> Result<Self, SkyImageError>
```

The content of a Radiance file (`.hdr`) with a panorama.

#### Errors

If it is no such file, it is damaged, or the picture is not twice as wide as high.

**Parameters**

- `file`: `&[u8]`

**Returns** [`Result<Self, SkyImageError>`](skyimageerror.md)

### from_faces

```rust
fn from_faces(faces: &[Image; 6]) -> Result<Self, SkyImageError>
```

Six pictures: right, left, up, down, front and back. Tools call this a cube map and
the faces +x, -x, +y, -y, +z and -z. The front looks north, against z.

#### Errors

If they are not squares of the same size, or have the wrong number of pixels.

**Parameters**

- `faces`: [`&[Image; 6]`](../ae-render/image.md)

**Returns** [`Result<Self, SkyImageError>`](skyimageerror.md)

## Traits

`Clone`, `Debug`
