---
title: "Input"
description: "Something that goes into a node."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# Input

```rust
use ae_gem_material_client::Input;
```

Something that goes into a node.

## Fields

### key

`&'a str`

What the file calls it.

### name

`&'a str`

What people see.

### holds

[`Holds`](holds.md)

What fits.

### unlinked

[`Unlinked<'a>`](unlinked.md)

What it is without a link.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
