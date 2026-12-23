---
title: "Place"
description: "Where an object is, relative to its parent."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# Place

```rust
use astra_engine_client::scene::Place;
```

Where an object is, relative to its parent.

## Fields

### position

`[f32; 3]`

In metres.

### rotation

`[f32; 3]`

In degrees around x, y and z. It turns around z first and y last.

### scale

`[f32; 3]`

Along its own axes.

## Functions

| Name | What it does |
|---|---|
| [`at`](#at) | At a position, not turned, at its own size. |
| [`turn`](#turn) | The rotation. |
| [`matrix`](#matrix) | The place as a matrix. |
| [`from_matrix`](#from_matrix) | The place that a matrix stands for. |

### at

```rust
fn at(position: [f32; 3]) -> Self
```

At a position, not turned, at its own size.

**Parameters**

- `position`: `[f32; 3]`

**Returns** `Self`

### turn

```rust
fn turn(&self) -> Quat
```

The rotation.

**Returns** `Quat`

### matrix

```rust
fn matrix(&self) -> Affine3A
```

The place as a matrix.

**Returns** `Affine3A`

### from_matrix

```rust
fn from_matrix(matrix: Affine3A) -> Self
```

The place that a matrix stands for. What cannot be said by a scale along the axes, as
after turning inside of a stretched parent, is left out.

**Parameters**

- `matrix`: `Affine3A`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
