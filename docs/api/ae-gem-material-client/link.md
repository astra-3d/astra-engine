---
title: "Link"
description: "Brings what a node gives to an input of another one."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/graph.rs"
generated: true
---

# Link

```rust
use ae_gem_material_client::Link;
```

Brings what a node gives to an input of another one.

## Fields

### from

[`End`](end.md)

An output.

### to

[`End`](end.md)

An input. It can have only one link.

### via

`Vec<[f32; 2]>`

Places that it is led through, so that it does not cross other things.

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
