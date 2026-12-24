---
title: "Meshes"
description: "The meshes that the shapes of a scene use."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/pool.rs"
generated: true
---

# Meshes

```rust
use astra_engine_client::scene::Meshes;
```

The meshes that the shapes of a scene use.

## Functions

### shape

```rust
fn shape(&self, entity: Entity) -> Option<&Arc<Mesh>>
```

The triangles that an entity shows, if it is a shape of a scene.

**Parameters**

- `entity`: `Entity`

**Returns** [`Option<&Arc<Mesh>>`](../ae-render/mesh.md)

### file

```rust
fn file(&self, entity: Entity) -> Option<&Path>
```

The file of the model that an entity shows.

**Parameters**

- `entity`: `Entity`

**Returns** `Option<&Path>`

### form

```rust
fn form(&self, entity: Entity) -> Option<&'static str>
```

The name of the form that an entity shows, such as `Box`. Nothing for a model.

**Parameters**

- `entity`: `Entity`

**Returns** `Option<&'static str>`

## Traits

`Component`, `Default`, `Resource`
