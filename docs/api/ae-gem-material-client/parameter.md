---
title: "Parameter"
description: "Something that each material of a kind can set."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/compile.rs"
generated: true
---

# Parameter

```rust
use ae_gem_material_client::Parameter;
```

Something that each material of a kind can set.

## Fields

### name

`String`

What people call it.

### node

`u64`

The node that it is from.

### at

`u32`

Its first word.

### default

[`Default`](default.md)

What it holds without being set.

## Traits

`Clone`, `Debug`, `PartialEq`
