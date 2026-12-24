---
title: "Form"
description: "How a node looks from outside."
kind: "struct"
package: "ae-gem-material-client"
source: "gems/material/client/src/library.rs"
generated: true
---

# Form

```rust
use ae_gem_material_client::Form;
```

How a node looks from outside.

## Fields

### name

`String`

What people see.

### group

`String`

The group in the menu.

### about

`String`

What it does.

### role

[`Role`](role.md)

What it is to the compiler.

### inputs

[`Vec<Port>`](port.md)

What goes in.

### outputs

[`Vec<Port>`](port.md)

What comes out.

## Traits

`Clone`, `Debug`, `From`, `PartialEq`
