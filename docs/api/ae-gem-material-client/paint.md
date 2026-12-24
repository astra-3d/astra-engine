---
title: "Paint"
description: "Paint on an entity with a MeshInstance."
kind: "component"
package: "ae-gem-material-client"
source: "gems/material/client/src/paint.rs"
generated: true
---

# Paint

```rust
use ae_gem_material_client::Paint;
```

Paint on an entity with a [`MeshInstance`](../ae-render/meshinstance.md). Its material sees it with the node "Paint".

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | No paint yet, with cells of so many metres. |
| [`cell`](#cell) | How large a cell is, in metres. |
| [`kept_in`](#kept_in) | Says which file of the project it is in, so that the part "Paint" does not read it again. |
| [`is_same`](#is_same) | Whether the paint itself is the same. |
| [`is_empty`](#is_empty) | Whether there is no paint at all. |
| [`size`](#size) | Bytes in memory, and the same again on the GPU. |
| [`at`](#at) | The paint at a place on the thing, in metres along its own axes. |
| [`dab`](#dab) | Touches the thing once with a brush. |
| [`to_bytes`](#to_bytes) | The bytes for a file. |
| [`from_bytes`](#from_bytes) | Reads what [`to_bytes`](paint.md#to_bytes) has made. |

### new

```rust
fn new(cell: f32) -> Self
```

No paint yet, with cells of so many metres. Finer paint takes more memory: a square metre
has about 100 kB with cells of 5 cm.

**Parameters**

- `cell`: `f32`

**Returns** `Self`

### cell

```rust
fn cell(&self) -> f32
```

How large a cell is, in metres.

**Returns** `f32`

### kept_in

```rust
fn kept_in(self, file: impl Into<String>) -> Self
```

Says which file of the project it is in, so that the part "Paint" does not read it again.

**Parameters**

- `file`: `impl Into<String>`

**Returns** `Self`

### is_same

```rust
fn is_same(&self, other: &Self) -> bool
```

Whether the paint itself is the same.

**Parameters**

- `other`: `&Self`

**Returns** `bool`

### is_empty

```rust
fn is_empty(&self) -> bool
```

Whether there is no paint at all.

**Returns** `bool`

### size

```rust
fn size(&self) -> usize
```

Bytes in memory, and the same again on the GPU.

**Returns** `usize`

### at

```rust
fn at(&self, place: Vec3) -> [f32; 4]
```

The paint at a place on the thing, in metres along its own axes.

**Parameters**

- `place`: `Vec3`

**Returns** `[f32; 4]`

### dab

```rust
fn dab(&mut self, at: Vec3, brush: &Brush, triangles: &[[Vec3; 3]]) -> bool
```

Touches the thing once with a brush. `triangles` is its surface around there; paint is only
kept close to it. Places are in metres along the axes of the thing. Returns whether
anything is different now.

**Parameters**

- `at`: `Vec3`
- `brush`: [`&Brush`](brush.md)
- `triangles`: `&[[Vec3; 3]]`

**Returns** `bool`

### to_bytes

```rust
fn to_bytes(&self) -> Vec<u8>
```

The bytes for a file.

**Returns** `Vec<u8>`

### from_bytes

```rust
fn from_bytes(file: &[u8]) -> Result<Self, String>
```

Reads what [`to_bytes`](paint.md#to_bytes) has made.

#### Errors

Fails if it is something else, or damaged.

**Parameters**

- `file`: `&[u8]`

**Returns** `Result<Self, String>`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`
