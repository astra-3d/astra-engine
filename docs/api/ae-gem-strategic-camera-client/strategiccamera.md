---
title: "StrategicCamera"
description: "A camera above the ground."
kind: "component"
package: "ae-gem-strategic-camera-client"
source: "gems/strategic-camera/client/src/lib.rs"
generated: true
---

# StrategicCamera

```rust
use ae_gem_strategic_camera_client::StrategicCamera;
```

A camera above the ground. It moves smoothly to the pose that its methods change.

An entity that gets it also gets `Camera, Transform`.

## Fields

### distances

`RangeInclusive<f32>`

The nearest and farthest distance to the ground, in metres.

### pitches

`[f32; 2]`

How steeply it looks down at those two distances, in radians.

## Functions

| Name | What it does |
|---|---|
| [`at`](#at) | Looks at a place from a distance. |
| [`pose`](#pose) | Where it is now. |
| [`go_to`](#go_to) | Goes to a place smoothly. |
| [`follow_ground`](#follow_ground) | Follows land that is not level. |
| [`pan`](#pan) | Moves over the ground: `right` and `forward` in metres, as seen by the camera. |
| [`turn`](#turn) | Turns around the focus, in radians. |
| [`zoom`](#zoom) | Multiplies the distance. |
| [`drag`](#drag) | Moves the ground along with the pointer, at once. |

### at

```rust
fn at(focus: Position, distance: f32) -> Self
```

Looks at a place from a distance.

**Parameters**

- `focus`: [`Position`](../ae-world/position.md)
- `distance`: `f32`

**Returns** `Self`

### pose

```rust
fn pose(&self) -> Pose
```

Where it is now.

**Returns** [`Pose`](pose.md)

### go_to

```rust
fn go_to(&mut self, focus: Position)
```

Goes to a place smoothly. For a jump, insert a new component.

**Parameters**

- `focus`: [`Position`](../ae-world/position.md)

### follow_ground

```rust
fn follow_ground(&mut self, height: impl Fn(Position) -> Option<f32>)
```

Follows land that is not level. `height` gives the height of the ground at a place, or
none where it is not known. Call it every frame, before [`MoveCamera`](movecamera.md).

**Parameters**

- `height`: [`impl Fn(Position) -> Option<f32>`](../ae-world/position.md)

### pan

```rust
fn pan(&mut self, right: f32, forward: f32)
```

Moves over the ground: `right` and `forward` in metres, as seen by the camera.

**Parameters**

- `right`: `f32`
- `forward`: `f32`

### turn

```rust
fn turn(&mut self, angle: f32)
```

Turns around the focus, in radians.

**Parameters**

- `angle`: `f32`

### zoom

```rust
fn zoom(&mut self, factor: f32, ray: Vec3)
```

Multiplies the distance. What is seen in the direction `ray` stays where it is in
the picture. `ray` is relative to the camera, as from `Camera::ray`.

**Parameters**

- `factor`: `f32`
- `ray`: `Vec3`

### drag

```rust
fn drag(&mut self, from: Vec3, to: Vec3)
```

Moves the ground along with the pointer, at once.

**Parameters**

- `from`: `Vec3`
- `to`: `Vec3`

## Traits

`Clone`, `Component`, `Debug`, `Default`
