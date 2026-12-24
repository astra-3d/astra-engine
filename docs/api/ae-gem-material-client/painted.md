---
title: "Painted"
description: "Materials for Me."
kind: "trait"
package: "ae-gem-material-client"
source: "gems/material/client/src/part.rs"
generated: true
---

# Painted

```rust
use ae_gem_material_client::Painted;
```

Materials for [`Me`](../ae-script/me.md).

## What it needs

### wear

```rust
fn wear(&mut self, file: &str)
```

Gives the object another material: `me.wear("materials/gold.amaterial")`.

**Parameters**

- `file`: `&str`

### set_material

```rust
fn set_material(&mut self, name: &str, value: impl Into<Value>)
```

Sets a parameter of its material, only for this object: `me.set_material("Glow", 2.0)`.
Colours are linear red, green and blue. This can be done in every picture.

**Parameters**

- `name`: `&str`
- `value`: [`impl Into<Value>`](value.md)
