---
title: "SpotLight"
description: "A lamp that shines in a cone, along the negative z axis of its Transform, as a camera looks."
kind: "component"
package: "ae-render"
source: "crates/ae-render/src/lights/mod.rs"
generated: true
---

# SpotLight

```rust
use astra_engine_client::prelude::*;
```

A lamp that shines in a cone, along the negative z axis of its [`Transform`](../ae-world/transform.md), as a camera
looks. The rest is as for a [`PointLight`](pointlight.md).

An entity that gets it also gets `Transform`.

## Fields

### color

`[f32; 3]`

Linear red, green and blue.

### strength

`f32`

How bright a white surface is that faces the lamp at a distance of 1 m, in the middle
of the cone. A narrower cone does not make it brighter.

### range

`f32`

Where the light ends, in metres.

### radius

`f32`

The radius of what shines, in metres.

### inner

`f32`

The angle from the middle of the cone up to which it is fully bright, in radians.

### outer

`f32`

The angle from the middle at which the light has become 0, in radians. Up to a quarter
turn, and always a little more than `inner`.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
