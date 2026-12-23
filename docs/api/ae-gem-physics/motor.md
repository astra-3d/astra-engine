---
title: "Motor"
description: "Turns or moves a Joint by itself."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/joint.rs"
generated: true
---

# Motor

```rust
use ae_gem_physics::Motor;
```

Turns or moves a [`Joint`](joint.md) by itself.

## Fields

### speed

`f32`

In degrees in a second for a hinge, and in m/s for a slider.

### force

`f32`

The most that it can do, in newton metres for a hinge and in newtons for a slider. With
a speed of 0 this is a brake.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
