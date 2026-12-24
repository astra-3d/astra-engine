---
title: "Role"
description: "What a node is to the compiler."
kind: "enum"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# Role

```rust
use ae_gem_material_client::Role;
```

What a node is to the compiler.

## Variants

### Plain

It is only its WGSL.

### Fixed

Numbers in the graph itself, in the value `value`.

### Parameter

What each material has for itself, called by the value `name`. A texture can have
`numbers` instead of `color` in its value `holds`.

### Surface

Where everything ends: how the surface looks.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
