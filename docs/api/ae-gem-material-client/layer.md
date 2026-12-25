---
title: "Layer"
description: "Something that a brush can put on a thing or on land, as a material calls it."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/compile.rs"
generated: true
---

# Layer

```rust
use ae_gem_material_client::Layer;
```

Something that a brush can put on a thing or on land, as a material calls it.

## Fields

### name

`String`

What people call it, such as "Moss". Without a name in the graph it is "First" and so on.

### is_used

`bool`

Whether the material shows it, or has a name for it.

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
