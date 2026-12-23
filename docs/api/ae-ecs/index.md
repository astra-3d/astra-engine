---
title: "ae-ecs"
description: "The entity component system of Astra Engine: bevy_ecs, re-exported in one place."
source: "crates/ae-ecs"
generated: true
---

# ae-ecs

In games it is `astra_engine::ecs`.

The entity component system: `bevy_ecs`, re-exported in one place.

## Owns

The choice and version of the ECS. Everything else in the engine, and every game,
imports it from here, so an upgrade starts in one crate.

## Does not own

A wrapper. The query and system API is Bevy's, and its documentation applies.

## Derives

Bevy's derive macros refer to a module called `bevy_ecs`. The `prelude` brings that
name into scope, so `#[derive(Component)]` works in a crate that does not depend on
`bevy_ecs` itself. In a module that does not import the prelude, add
`use ae_ecs::bevy_ecs;`.

```rust
use ae_ecs::prelude::*;

#[derive(Component)]
struct Health(u32);

let mut world = World::new();
let unit = world.spawn(Health(100)).id();
assert_eq!(world.get::<Health>(unit).unwrap().0, 100);
```
