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

### Look

The same as something that goes on, to be mixed with others.

### Taken

What another graph puts in that uses this one, called by the value `name`.

### Given

What another graph gets from this one, called by the value `name`.

### Part

Another graph, from the file in its value `file`.

### Code

WGSL, from the file in its value `file`.

### Paint

What brushes have put on the thing.

### Switch

One of its two inputs, as its value `on` says.

### Quality

The input for the quality that the game has now.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
