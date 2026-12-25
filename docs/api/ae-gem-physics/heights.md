---
title: "Heights"
description: "The heights of a Shape::Ground, at the corners of squares."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Heights

```rust
use ae_gem_physics::Heights;
```

The heights of a [`Shape::Ground`](shape.md#ground), at the corners of squares.

## Fields

### count

`[usize; 2]`

How many there are along x and along z. Both at least 2.

### spacing

`f32`

From one to the next, in metres.

### heights

`Vec<f32>`

In metres. Rows go from low to high z, and in a row x grows. The entity is in the
middle of them. The first and the last corner of a square are joined by the edge
between its two triangles.

### holes

`Vec<usize>`

The numbers of heights in the middle of a hole. A triangle with two of them is not there.

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
