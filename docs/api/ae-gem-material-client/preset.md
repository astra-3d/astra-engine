---
title: "Preset"
description: "What a Parameter is."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/compile.rs"
generated: true
---

# Preset

```rust
use ae_gem_material_client::Preset;
```

What a [`Parameter`](parameter.md) is.

## Variants

### Number

A number.

- `f32`

### Color

Linear red, green and blue.

- `[f32; 3]`

### Texture

A picture.

- `file`: `String`. Its file, or nothing for white
- `is_data`: `bool`. Its numbers are no colours, such as roughness

## Traits

`Clone`, `Debug`, `PartialEq`
