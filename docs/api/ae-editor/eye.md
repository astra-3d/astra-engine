---
title: "Eye"
description: "Where the scene is looked at from."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/eye.rs"
generated: true
---

# Eye

```rust
use ae_editor::Eye;
```

Where the scene is looked at from. X goes right, Y up and Z to the viewer.

## Fields

### yaw

`f32`

Around the upright axis, in radians.

### pitch

`f32`

Above the floor, in radians.

### distance

`f32`

To what is looked at, in metres.

### target

`Vec3`

What is looked at.

## Constants

### SPREAD

```rust
const SPREAD: f32 = 0.36;
```

The tangent of half the angle of view, from the middle to the top.

## Functions

| Name | What it does |
|---|---|
| [`framing`](#framing) | Sees a whole box, a little from above. |
| [`standing`](#standing) | One that is at a place and looks as something there is turned, along its -Z. |
| [`nearer`](#nearer) | As near as one looks at a whole scene, of which the far corners matter least. |
| [`axes`](#axes) | Right, up and forward. |
| [`position`](#position) | Where the eye is. |
| [`orbit`](#orbit) | Goes around what is looked at, by radians. |
| [`look`](#look) | Looks around from where the eye is, by radians. |
| [`fly`](#fly) | Moves without turning: right, up and forward, in metres. |
| [`camera`](#camera) | The camera that sees the same. |
| [`ray`](#ray) | The direction in which one sees a place of a picture of this shape, from -1 to 1 like [`project`](eye.md#project). |
| [`zoom`](#zoom) | Goes nearer, or away with negative steps. |
| [`pan`](#pan) | Moves along with the pointer, in shares of the height of the picture. |
| [`project`](#project) | Where a point is in a picture of this shape: -1 to 1 from left to right and from bottom to top. |

### framing

```rust
fn framing([low, high]: [Vec3; 2]) -> Self
```

Sees a whole box, a little from above.

**Parameters**

- `[low, high]`: `[Vec3; 2]`

**Returns** `Self`

### standing

```rust
fn standing(at: Vec3, turn: Quat, distance: f32) -> Self
```

One that is at a place and looks as something there is turned, along its -Z. It cannot lean
to a side.

**Parameters**

- `at`: `Vec3`
- `turn`: `Quat`
- `distance`: `f32`

**Returns** `Self`

### nearer

```rust
fn nearer(self) -> Self
```

As near as one looks at a whole scene, of which the far corners matter least.

**Returns** `Self`

### axes

```rust
fn axes(self) -> [Vec3; 3]
```

Right, up and forward.

**Returns** `[Vec3; 3]`

### position

```rust
fn position(self) -> Vec3
```

Where the eye is.

**Returns** `Vec3`

### orbit

```rust
fn orbit(&mut self, yaw: f32, pitch: f32)
```

Goes around what is looked at, by radians.

**Parameters**

- `yaw`: `f32`
- `pitch`: `f32`

### look

```rust
fn look(&mut self, yaw: f32, pitch: f32)
```

Looks around from where the eye is, by radians.

**Parameters**

- `yaw`: `f32`
- `pitch`: `f32`

### fly

```rust
fn fly(&mut self, by: Vec3)
```

Moves without turning: right, up and forward, in metres.

**Parameters**

- `by`: `Vec3`

### camera

```rust
fn camera(self) -> (Camera, Sector, Transform)
```

The camera that sees the same.

**Returns** [`(Camera, Sector, Transform)`](../ae-look/camera.md)

### ray

```rust
fn ray(self, [x, y]: [f32; 2], width_by_height: f32) -> Vec3
```

The direction in which one sees a place of a picture of this shape, from -1 to 1 like
[`project`](eye.md#project).

**Parameters**

- `[x, y]`: `[f32; 2]`
- `width_by_height`: `f32`

**Returns** `Vec3`

### zoom

```rust
fn zoom(&mut self, steps: f32)
```

Goes nearer, or away with negative steps.

**Parameters**

- `steps`: `f32`

### pan

```rust
fn pan(&mut self, x: f32, y: f32)
```

Moves along with the pointer, in shares of the height of the picture.

**Parameters**

- `x`: `f32`
- `y`: `f32`

### project

```rust
fn project(self, point: Vec3, width_by_height: f32) -> Option<[f32; 2]>
```

Where a point is in a picture of this shape: -1 to 1 from left to right and from
bottom to top. None behind the eye.

**Parameters**

- `point`: `Vec3`
- `width_by_height`: `f32`

**Returns** `Option<[f32; 2]>`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
