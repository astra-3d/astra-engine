---
title: "Form"
description: "The form of an entity that has a shape."
kind: "component"
package: "ae-scene"
source: "crates/ae-scene/src/form.rs"
generated: true
---

# Form

```rust
use astra_engine::scene::Form;
```

The form of an entity that has a [shape](index.md#shape). Those that are no model are about one
metre large, before the scale of the entity.

## Variants

### Box

A cube with sides of 1 m.

### Ball

1 m wide.

### Cylinder

1 m wide and high.

### Cone

1 m wide and high.

### Capsule

1 m wide and 2 m high.

### Plane

1 m wide and long, and flat.

### Model

The triangles of a glTF file.

- `PathBuf`

## Functions

### is_model

```rust
fn is_model(&self) -> bool
```

Whether its triangles are in a file.

**Returns** `bool`

### read

```rust
fn read(set: &Settings<'_>, folder: &Path) -> Option<Self>
```

The form that a [shape](index.md#shape) is set to. `folder` is where paths begin. Nothing
for a model without a file.

**Parameters**

- `set`: [`&Settings<'_>`](settings.md)
- `folder`: `&Path`

**Returns** `Option<Self>`

## Traits

`Clone`, `Component`, `Debug`, `Eq`, `Hash`, `PartialEq`
