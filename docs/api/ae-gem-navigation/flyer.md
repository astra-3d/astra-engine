---
title: "Flyer"
description: "Flies where a Trip leads, around whatever is in the way."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/fly.rs"
generated: true
---

# Flyer

```rust
use ae_gem_navigation::Flyer;
```

Flies where a [`Trip`](trip.md) leads, around whatever is in the way. It has no weight, and stays in
the air where it is when it has nowhere to go.

It is a free body of the gem for physics, so it bumps into things and can be pushed. Ways are
for the ball around its [`Collider`](../ae-gem-physics/collider.md).

```rust
use ae_gem_navigation::{Flyer, NavigationGem, Trip, Way};
use ae_gem_physics::PhysicsGem;
use astra_engine::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem).add_gem(NavigationGem);
let goal = Position::default() + Vec3::new(4.0, 9.0, 0.0);
let drone = (Flyer::default(), Trip::to(goal, 6.0), Transform::at(Vec3::Y * 2.0));
let drone = app.world_mut().spawn(drone).id();
app.run_ticks(60 * 4).unwrap();
assert!(app.world().get::<Way>(drone).unwrap().has_arrived());
```

An entity that gets it also gets `Transform, Way, Flight, Body = floating(), Collider = ball()`.

## Fields

### quick

`f32`

How quickly it changes its speed, in m/s².

### turns

`f32`

How quickly it turns to where it flies, in degrees in a second. 0 leaves that to others.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
