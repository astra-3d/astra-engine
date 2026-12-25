---
title: "Body"
description: "Lets an entity move with everything that is a part of it."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Body

```rust
use ae_gem_physics::Body;
```

Lets an entity move with everything that is a part of it. It needs a [`Collider`](collider.md), its own
or one that is [`PartOf`](partof.md) it, to touch others.

An entity that gets it also gets `Transform, Velocity, Pushes`.

## Fields

### moves

[`Moves`](moves.md)

What moves it.

### mass

`f32`

Its mass in kilograms, spread evenly over its colliders.

### gravity

`f32`

How much of gravity it feels: 1 for all, 0 to float, less than 0 to rise.

### drag

`f32`

How quickly it loses speed by itself, in shares of its speed in a second.

### spin_drag

`f32`

How quickly it stops turning by itself.

### sleeps_below

`f32`

It falls asleep if no point of it is faster than this for half a second, in m/s. Then it
costs nothing, until something touches it or it gets another speed. 0 keeps it awake.

### locks

[`Locks`](locks.md)

Ways in which it cannot move.

### is_bullet

`bool`

Never passes through other moving bodies, however fast it is. This costs more. Fast
bodies stop at things that do not move in any case.

## Functions

### by_rules

```rust
fn by_rules() -> Self
```

One that moves only [by rules](moves.md#byrules).

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
