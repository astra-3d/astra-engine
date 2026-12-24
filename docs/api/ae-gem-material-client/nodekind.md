---
title: "NodeKind"
description: "A kind of node."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/nodes.rs"
generated: true
---

# NodeKind

```rust
use ae_gem_material_client::NodeKind;
```

A kind of node.

## Fields

### key

`&'static str`

What the file calls it.

### name

`&'static str`

What people see.

### group

`&'static str`

The group in the menu.

### about

`&'static str`

What it does, in a sentence.

### inputs

[`&'static [Input]`](input.md)

What goes in.

### outputs

[`&'static [Output]`](output.md)

What comes out.

### body

`&'static str`

WGSL that is worked out once for all outputs, or nothing.

### needs

`&'static [&'static str]`

The names of the functions in `library.wgsl` that it calls.

### role

[`Role`](role.md)

What makes it more than WGSL.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
