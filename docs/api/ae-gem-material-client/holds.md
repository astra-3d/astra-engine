---
title: "Holds"
description: "What goes through a port."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# Holds

```rust
use ae_gem_material_client::Holds;
```

What goes through a port.

## Variants

### Wide

So many numbers, from 1 to 4. One number also fits where more are asked for.

- `u8`

### Fit

As many numbers as the widest input of the node that also fits.

### Texture

A texture.

### Look

Everything that a surface looks like at a place: colour, roughness, normal and the rest.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
