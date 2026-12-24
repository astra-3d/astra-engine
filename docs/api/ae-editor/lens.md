---
title: "Lens"
description: "How a scene is seen in a part of the window."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/lens.rs"
generated: true
---

# Lens

```rust
use ae_editor::Lens;
```

How a scene is seen in a part of the window.

## Fields

### eye

[`Eye`](eye.md)

From where.

### area

`Rect`

In which part of the window.

## Functions

| Name | What it does |
|---|---|
| [`shape`](#shape) | Its width as a share of its height. |
| [`at`](#at) | Where a place of the scene is in the window. |
| [`ray`](#ray) | The direction from the eye through a place of the window. |
| [`depth`](#depth) | How far ahead of the eye a place is. |
| [`reach`](#reach) | How long something at a place has to be to look as long as a handle, which is [`LONG`](index.md#long). |

### shape

```rust
fn shape(self) -> f32
```

Its width as a share of its height.

**Returns** `f32`

### at

```rust
fn at(self, p: Vec3) -> Option<Point>
```

Where a place of the scene is in the window. None if it is behind the eye, or far outside.

**Parameters**

- `p`: `Vec3`

**Returns** `Option<Point>`

### ray

```rust
fn ray(self, p: Point) -> Vec3
```

The direction from the eye through a place of the window.

**Parameters**

- `p`: `Point`

**Returns** `Vec3`

### depth

```rust
fn depth(self, p: Vec3) -> f32
```

How far ahead of the eye a place is.

**Parameters**

- `p`: `Vec3`

**Returns** `f32`

### reach

```rust
fn reach(self, p: Vec3) -> f32
```

How long something at a place has to be to look as long as a handle, which is [`LONG`](index.md#long).

**Parameters**

- `p`: `Vec3`

**Returns** `f32`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
