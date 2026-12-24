---
title: "Character"
description: "Lets an entity walk like a person."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/character.rs"
generated: true
---

# Character

```rust
use ae_gem_physics::Character;
```

Lets an entity walk like a person. Tell it where to with [`Walk`](walk.md), and read [`Footing`](footing.md).

It has the form of its [`Collider`](collider.md), which should be a capsule, and a [`Body`](body.md) that moves
[by rules](moves.md#byrules), whatever that says. Its place is where the entity is, so
with an ordinary capsule that is its middle and not its feet.

Collisions do not throw it around. It stops at free bodies and pushes them with
[`strength`](character.md#strength). Down is always against y.

An entity that gets it also gets `Transform, Walk, Footing, Body = Body::by_rules(), Collider = person()`.

## Fields

### step

`f32`

The highest step that it walks up without a jump, in metres.

### slope

`f32`

The steepest ground that it can stand on, in degrees.

### quickness

`f32`

How quickly it reaches its speed on the ground, in m/s².

### air

`f32`

The same in the air: 0 to have no control there.

### gravity

`f32`

How much of gravity it feels.

### strength

`f32`

How hard it pushes free bodies that are in its way, in newtons.

### grace

`f32`

For how long it can still jump after a ledge, and how long before landing it can ask for
the next jump, in seconds. Without it, people think that keys do not work.

### crouch

`f32`

How high it is while it crouches, as a part of its height: 0.6 for a person.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
