---
title: "Shape"
description: "The form of a Collider, around the place of its entity."
kind: "enum"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Shape

```rust
use ae_gem_physics::Shape;
```

The form of a [`Collider`](collider.md), around the place of its entity. The scale of the [`Transform`](../ae-world/transform.md)
changes it too.

## Variants

### Box

A box with these sides.

- `Vec3`

### Ball

A ball with this radius. With an uneven scale, it is as large as its longest axis.

- `f32`

### Capsule

An upright cylinder with round ends. This is the best form for people.

- `radius`: `f32`. The radius
- `height`: `f32`. From one end to the other, with the round ends

### Cylinder

An upright cylinder.

- `radius`: `f32`. The radius
- `height`: `f32`. From one end to the other

### Cone

A cone that points up. Its middle is at half its height.

- `radius`: `f32`. The radius at the bottom
- `height`: `f32`. From the bottom to the tip

### Hull

The form that a tight foil around these points would have.

- `Arc<Vec<Vec3>>`

### Mesh

Triangles, as they are. For things that do not move, such as buildings. A
[free](moves.md#freely) body becomes a [`Hull`](shape.md#hull) instead, because triangles
have no inside.

- [`Arc<Triangles>`](triangles.md)

### Ground

Ground made of heights, which is quicker and smaller than triangles. For things that do
not move, like [`Mesh`](shape.md#mesh). It cannot be mirrored.

- [`Arc<Heights>`](heights.md)

## Traits

`Clone`, `Debug`, `PartialEq`
