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

`&'a str`

What the file calls it.

### name

`&'a str`

What people see.

### holds

[`Holds`](holds.md)

What it is.

### code

`&'a str`

WGSL. `{key}` is an input, `{it}` the [`body`](nodekind.md#body).

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
