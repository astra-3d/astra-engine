---
title: "Materials"
description: "The materials of the project that are in use, by their paths in it, such as materials/lava.amaterial."
kind: "resource"
package: "ae-gem-material-client"
source: "gems/material/client/src/files.rs"
generated: true
---

# Materials

```rust
use ae_gem_material_client::Materials;
```

The materials of the project that are in use, by their paths in it, such as
`materials/lava.amaterial`.

## Functions

### mistake

```rust
fn mistake(&self, file: &str) -> Option<&Mistake>
```

What is wrong with a file, if it is in use and its newest version cannot be drawn.

**Parameters**

- `file`: `&str`

**Returns** [`Option<&Mistake>`](mistake.md)

### parameters

```rust
fn parameters(&self, file: &str) -> &[Parameter]
```

What the materials of a file can set, if it is in use.

**Parameters**

- `file`: `&str`

**Returns** [`&[Parameter]`](parameter.md)

## Traits

`Component`, `Default`, `Resource`
