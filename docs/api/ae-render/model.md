---
title: "Model"
description: "A shape with its materials and textures, not yet part of a Scene."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/model.rs"
generated: true
---

# Model

```rust
use astra_engine_client::prelude::*;
```

A shape with its materials and textures, not yet part of a [`Scene`](scene.md).

All nodes of the file become one mesh, with one primitive for each material. A copy of
the model is then a single instance.

## Functions

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, ModelError>
```

Reads a `.gltf` or `.glb` file, and the files it names.

#### Errors

If the file cannot be read, is damaged or needs something unsupported.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, ModelError>`](modelerror.md)

### rig

```rust
fn rig(&self) -> Option<&Rig>
```

The bones, if something in the file can move.

**Returns** [`Option<&Rig>`](rig.md)

### mesh

```rust
fn mesh(&self) -> &Mesh
```

The shape. Its materials belong to the model and not to a scene.

**Returns** [`&Mesh`](mesh.md)

## Traits

`Clone`, `Debug`, `Default`
