---
title: "Joint"
description: "Holds the Body of an entity to another one, or to the world."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/joint.rs"
generated: true
---

# Joint

```rust
use ae_gem_physics::Joint;
```

Holds the [`Body`](body.md) of an entity to another one, or to the world.

The two are joined as they are when this is added, so put them in their places first. The
entity can also be [`PartOf`](partof.md) a body: one body can have many joints in this way.

```rust
use ae_gem_physics::{Body, Collider, Joint, Link, PhysicsGem, Shape};
use astra_engine::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem);
let door = (Body::default(), Collider::new(Shape::Box(Vec3::new(1.0, 2.0, 0.1))));
// The hinge is on its left side, and stands upright.
let hinge = Joint::new(None, Link::HINGE).at(Vec3::X * -0.5).around(Vec3::Y);
let door = app.world_mut().spawn((door, hinge, Transform::at(Vec3::Y))).id();
app.run_ticks(20).unwrap();
let place = app.world().get::<Transform>(door).unwrap().translation;
assert!(place.distance(Vec3::Y) < 0.01);
```

An entity that gets it also gets `Transform`.

## Fields

### to

`Option<Entity>`

What holds it. Without one, or if that has no body, it is held by the world.

### link

[`Link`](link.md)

How it is held.

### place

`Vec3`

Where it is held, seen from the entity, before its scale.

### axis

`Vec3`

What it turns around or slides along, seen from the entity.

### there

`Vec3`

The other end of a rope or spring, seen from what holds it and before its scale. Seen
from `place` if the world holds it.

### rest

`Option<Quat>`

How the entity is turned, seen from what holds it, where the angles of a hinge or a socket
are 0. Without it, that is how it is when the two are joined.

### collides

`bool`

Whether the two bodies still collide with each other. Things without a body, such as
walls, always do.

### strength

`f32`

It breaks at a pull of this many newtons, and [`Physics::broken`](physics.md#broken) tells.

## Functions

### new

```rust
fn new(to: Option<Entity>, link: Link) -> Self
```

Held at the place of the entity, with an upright axis. It never breaks.

**Parameters**

- `to`: `Option<Entity>`
- `link`: [`Link`](link.md)

**Returns** `Self`

### at

```rust
fn at(self, place: Vec3) -> Self
```

Held at another place, seen from the entity.

**Parameters**

- `place`: `Vec3`

**Returns** `Self`

### around

```rust
fn around(self, axis: Vec3) -> Self
```

Turns around or slides along another axis, seen from the entity.

**Parameters**

- `axis`: `Vec3`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
