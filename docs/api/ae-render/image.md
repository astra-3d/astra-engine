---
title: "Image"
description: "A picture for a surface, row by row from the top."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/texture.rs"
generated: true
---

# Image

```rust
use astra_engine_client::render::Image;
```

A picture for a surface, row by row from the top.

## Fields

### size

`[u32; 2]`

Width and height in pixels.

### pixels

`Vec<[u8; 4]>`

The pixels.

### kind

[`ImageKind`](imagekind.md)

What they mean.

## Functions

### read

```rust
fn read(path: impl AsRef<Path>, kind: ImageKind) -> Result<Self, String>
```

Reads a PNG or JPEG file.

#### Errors

Tells why the file cannot be read, for people.

**Parameters**

- `path`: `impl AsRef<Path>`
- `kind`: [`ImageKind`](imagekind.md)

**Returns** `Result<Self, String>`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
