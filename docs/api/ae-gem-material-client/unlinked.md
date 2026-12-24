---
title: "Unlinked"
description: "What an input has without a link."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# Unlinked

```rust
use ae_gem_material_client::Unlinked;
```

What an input has without a link.

## Variants

### Number

This number in every part, or the one in the file.

- `f32`

### Numbers

These numbers, or those in the file.

- `&'static [f32]`

### Code

This WGSL, such as the texture coordinates of the mesh.

- `&'static str`

### Nothing

It has to have a link.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
