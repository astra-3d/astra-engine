---
title: "astra-engine"
description: "Astra Engine: a 3D game engine for large, persistent, online worlds."
source: "crates/astra-engine"
generated: true
---

# astra-engine

In games it is `astra_engine_client::astra_engine`.

Astra Engine: a 3D game engine for large, persistent, online worlds.

This crate is what games and gems depend on. It re-exports the crates of the engine and
has no code of its own.

| Module | Crate | Contents |
|---|---|---|
| `app` | `ae-app` | `App`, gems, schedules, the headless runner |
| `core` | `ae-core` | Time and logging |
| `ecs` | `ae-ecs` | Entities, components, systems |
| `world` | `ae-world` | Places in the world |
| `scene` | `ae-scene` | Scene files, and what they become |
| `script` | `ae-script` | Behaviour of single objects |
| `input` | `ae-input` | What the player presses, which nobody does on a server |
| `look` | `ae-look` | Cameras, lamps and smooth movement, as data |
| `math` | `glam` | Vectors, matrices, rotations |

```rust
use astra_engine::prelude::*;

#[derive(Component)]
struct Age(u64);

fn grow(mut query: Query<&mut Age>) {
    for mut age in &mut query {
        age.0 += 1;
    }
}

let mut app = App::new();
app.world_mut().spawn(Age(0));
app.add_systems(FixedUpdate, grow);
app.run_ticks(10).unwrap();
```

## Status

Windows and drawing are in `astra-engine-client`. See the roadmap in `PROJECT.md`.
