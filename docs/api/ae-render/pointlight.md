---
title: "PointLight"
description: "A lamp that shines to all sides from the place of its Transform."
kind: "component"
package: "ae-render"
source: "crates/ae-render/src/lights/mod.rs"
generated: true
---

# PointLight

```rust
use astra_engine_client::prelude::*;
```

A lamp that shines to all sides from the place of its [`Transform`](../ae-world/transform.md).

The scale of the transform does not matter. With [`Smooth`](smooth.md) it moves
smoothly between ticks, like a mesh.

Values that make no sense do no harm: a lamp whose place or numbers are not finite is dark,
and others are brought into the limits that are named here.

An entity that gets it also gets `Transform`.

## Fields

### color

`[f32; 3]`

Linear red, green and blue.

### strength

`f32`

How bright a white surface is that faces the lamp at a distance of 1 m, in the unit of
[`Sun::color`](sun.md#color). It falls with the square of the distance: with 9, a
surface 3 m away is as bright as in a sun of brightness 1. From 0 to 10 million.

The nights of games are much brighter than real ones, so do not convert from lumens.
With the night of the atmosphere gem, a lantern has about 0.3, a street lamp 2 to 5 and
a floodlight of a harbour 50.

### range

`f32`

Where the light ends, in metres, up to 100 km. It gets weaker towards that and is
exactly 0 there. Lamps with a short range are cheaper.

### radius

`f32`

The size of what shines, as the radius of a ball in metres, from 1 mm on. Shine on
smooth surfaces gets this wide.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
