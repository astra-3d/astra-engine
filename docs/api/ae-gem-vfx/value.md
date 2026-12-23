---
title: "Value"
description: "A typed value for a named parameter."
kind: "enum"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/controls.rs"
generated: true
---

# Value

```rust
use ae_gem_vfx::Value;
```

A typed value for a named parameter.

## Variants

### Rgb

Linear RGB multipliers.

- `[f32; 3]`

### Number

A brightness or width multiplier.

- `f32`

### Point

A sector-relative destination for a bolt.

- [`Position`](../ae-world/position.md)

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
