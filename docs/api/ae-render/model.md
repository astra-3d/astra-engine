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

| Name | What it does |
|---|---|
| [`read`](#read) | Reads a `.gltf` or `.glb` file, and the files it names. |
| [`with_detail`](#with_detail) | Chooses the versions with fewer triangles that it is drawn with. |
| [`kept_in`](#kept_in) | Keeps what [`Detail::Regolith`](detail.md#regolith) has made ready in this file, and takes it from there the next time. |
| [`ready`](#ready) | Does all that takes long in [`Scene::add_model`](scene.md#add_model), such as the versions with fewer triangles and smaller textures. |
| [`own_levels`](#own_levels) | How many versions with fewer triangles came with the file. |
| [`rig`](#rig) | The bones, if something in the file can move. |
| [`mesh`](#mesh) | The shape. |

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, ModelError>
```

Reads a `.gltf` or `.glb` file, and the files it names.

Versions with fewer triangles are known by the extension `MSFT_lod`, or by names of nodes
or meshes that end like `_LOD0` and `_LOD1`. The scene draws one of them at a time.

#### Errors

If the file cannot be read, is damaged or needs something unsupported.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, ModelError>`](modelerror.md)

### with_detail

```rust
fn with_detail(self, detail: Detail) -> Self
```

Chooses the versions with fewer triangles that it is drawn with.

**Parameters**

- `detail`: [`Detail`](detail.md)

**Returns** `Self`

### kept_in

```rust
fn kept_in(self, file: impl Into<PathBuf>) -> Self
```

Keeps what [`Detail::Regolith`](detail.md#regolith) has made ready in this file, and takes it from there the
next time. It is written again if the model has changed.

**Parameters**

- `file`: `impl Into<PathBuf>`

**Returns** `Self`

### ready

```rust
fn ready(self) -> Self
```

Does all that takes long in [`Scene::add_model`](scene.md#add_model), such as the versions with fewer triangles
and smaller textures. This may be in any thread, so that a game does not stop for it. Comes
after [`with_detail`](model.md#with_detail) and [`kept_in`](model.md#kept_in).

**Returns** `Self`

### own_levels

```rust
fn own_levels(&self) -> usize
```

How many versions with fewer triangles came with the file.

**Returns** `usize`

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
