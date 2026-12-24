---
title: "Link"
description: "The way in which a Joint holds a body."
kind: "enum"
package: "ae-gem-physics"
source: "gems/physics/shared/src/joint.rs"
generated: true
---

# Link

```rust
use ae_gem_physics::Link;
```

The way in which a [`Joint`](joint.md) holds a body.

## Variants

### Fixed

Nothing can move, as if it were glued.

### Hinge

It turns around the axis, like a door or a wheel.

- `range`: `Option<[f32; 2]>`. How far it can turn against the clock and with it, in degrees from where it was joined, such as `[-90, 0]`
- `motor`: [`Option<Motor>`](motor.md). What turns it

### Ball

It turns in every way around the place, like a shoulder or the link of a chain.

### Socket

Like a ball, but it cannot turn all the way, like a shoulder or a hip.

- `swing`: `f32`. How far the axis can lean to each side, in degrees
- `twist`: `f32`. How far it can turn around the axis to each side, in degrees

### Slider

It slides along the axis without turning, like a drawer.

- `range`: `Option<[f32; 2]>`. How far it can go, in metres from where it was joined
- `motor`: [`Option<Motor>`](motor.md). What moves it

### Rope

It can come nearer, but not go further away.

- `length`: `f32`. In metres

### Spring

It is pulled and pushed until it is this far away.

- `length`: `f32`. In metres
- `stiffness`: `f32`. The force for each metre that is missing, in N/m
- `damping`: `f32`. How quickly it stops to swing, in N·s/m

## Constants

### HINGE

```rust
const HINGE: Self = _;
```

A hinge that turns freely.

### SLIDER

```rust
const SLIDER: Self = _;
```

A slider without an end.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
