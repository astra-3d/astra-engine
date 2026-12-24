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

`&'a str`

What the file calls it.

### name

`&'a str`

What people see.

### group

`&'a str`

The group in the menu.

### about

`&'a str`

What it does, in a sentence.

### inputs

[`&'a [Input<'a>]`](input.md)

What goes in.

### outputs

[`&'a [Output<'a>]`](output.md)

What comes out.

### body

`&'a str`

WGSL that is worked out once for all outputs, or nothing.

### jumps

`&'a str`

The body for coordinates that jump from pixel to pixel, or nothing if it is the same.
`{smooth}` are those of the input `uv` without jumps.

### smooth

`&'a str`

What an output with two numbers is without jumps, if the node makes some.

### corner

[`Corner`](corner.md)

How it works where corners are moved.

### needs

`&'a [&'static str]`

The names of the functions in `library.wgsl` that it calls.

### role

[`Role`](role.md)

What makes it more than WGSL.

## Traits

`Clone`, `Copy`, `Debug`, `From`, `PartialEq`
