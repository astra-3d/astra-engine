---
title: "Value"
description: "A value in a file."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/graph.rs"
generated: true
---

# Value

```rust
use ae_gem_material_client::Value;
```

A value in a file.

## Variants

### Number

One number.

- `f32`

### Numbers

Two to four numbers: a direction, a place or a colour.

- `Vec<f32>`

### Text

A name, a choice or a file.

- `String`

## Traits

`Clone`, `Debug`, `Deserialize`, `From`, `PartialEq`, `Serialize`
