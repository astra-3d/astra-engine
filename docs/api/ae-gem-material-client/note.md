---
title: "Note"
description: "A text beside the nodes."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/graph.rs"
generated: true
---

# Note

```rust
use ae_gem_material_client::Note;
```

A text beside the nodes.

## Fields

### id

`u64`

Its number, which no node and no other note has.

### at

`[f32; 2]`

Where it is, and how large.

### size

`[f32; 2]`

Width and height.

### text

`String`

What it says.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
