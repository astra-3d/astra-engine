---
title: "Node"
description: "One step of a Graph."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/graph.rs"
generated: true
---

# Node

```rust
use ae_gem_material_client::Node;
```

One step of a [`Graph`](graph.md).

## Fields

### id

`u64`

Its number, which no other node of the graph has.

### kind

`String`

The key of a [`NodeKind`](nodekind.md), such as `multiply`.

### at

`[f32; 2]`

Where it is shown.

### values

[`BTreeMap<String, Value>`](value.md)

Settings, and values of inputs without a link, by their keys. What is not here has its
default.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
