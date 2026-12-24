---
title: "Output"
description: "Something that comes out of a node."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# Output

```rust
use ae_gem_material_client::Output;
```

Something that comes out of a node.

## Fields

### key

`&'static str`

What the file calls it.

### name

`&'static str`

What people see.

### holds

[`Holds`](holds.md)

What it is.

### code

`&'static str`

WGSL. `{key}` is an input, `{it}` the [`body`](nodekind.md#body).

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
