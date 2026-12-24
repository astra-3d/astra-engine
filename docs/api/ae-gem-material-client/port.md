---
title: "Port"
description: "An input or an output of a Form."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/library.rs"
generated: true
---

# Port

```rust
use ae_gem_material_client::Port;
```

An input or an output of a [`Form`](form.md).

## Fields

### key

`String`

What the file calls it.

### name

`String`

What people see.

### holds

[`Holds`](holds.md)

What fits.

### preset

[`Option<Value>`](value.md)

What it is without a link, if it can be set.

### is_color

`bool`

Its numbers are a colour.

## Traits

`Clone`, `Debug`, `PartialEq`
