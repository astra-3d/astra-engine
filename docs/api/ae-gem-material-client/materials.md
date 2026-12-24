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

### change

```rust
fn change(&mut self, scene: &mut Scene, file: &str, contents: &Contents)
```

Shows a file as if it had this in it, until it changes on the disk. That is for programs
that edit it. Nothing happens if the file is not in use.

**Parameters**

- `scene`: [`&mut Scene`](../ae-render/scene.md)
- `file`: `&str`
- `contents`: [`&Contents`](contents.md)

## Traits

`Component`, `Default`, `Resource`
