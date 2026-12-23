---
title: "Physics"
description: "Things that fall and collide, characters, and rays."
---

# Physics

Physics is a gem, so a game has it only if it asks for it:

```rust
use ae_gem_physics_client::PhysicsClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsClientGem)
    .set_tick_rate(TickRate::new(60).unwrap());
```

A game for one player is best with 60 ticks in a second, as here. A server without graphics uses `PhysicsGem` from [`ae-gem-physics`](../api/ae-gem-physics/index.md).

## Three parts

| Part | What it does | In Unity |
|---|---|---|
| **Collider** | Others cannot pass through it. Alone it never moves, like a wall | Collider |
| **Body** | Lets it fall, roll and be pushed | Rigidbody |
| **Character** | Lets it walk like a person | Character Controller |

New shapes get a collider by themselves. In the scene it is a green outline around a selected object. [Parts](parts.md) has every setting.

A collider inside of an object with a body belongs to that body. So a table is one object with a body, and inside of it a top and four legs with colliders.

**Moves: By scripts** is for bodies that nothing pushes, such as lifts and doors. Move them in `fixed_update`, and they take along what stands on them.

## Pushing and throwing

[`Physical`](../api/ae-gem-physics-client/physical.md) gives `me` the functions for physics:

```rust
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Flies up while a key is held.
    pub struct Rocket {
        /// How hard it pushes.
        #[range(0.0..=1000.0)]
        #[unit("N")]
        force: f32 = 20.0,
    }
}

impl Script for Rocket {
    fn fixed_update(&mut self, me: &mut Me) {
        if me.key(KeyCode::Space) {
            me.push(Vec3::Y * self.force);
        }
    }
}
```

- `push` is for something that goes on, like an engine. Do it in every tick.
- `kick` is for something that happens once, like a hit.
- `set_velocity` gives it another speed at once, whatever its mass is.

## Touching

```rust
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Breaks when it is hit hard.
    pub struct Glass {
        /// How fast something has to be.
        #[range(0.0..=100.0)]
        #[unit("m/s")]
        holds: f32 = 3.0,
    }
}

impl Script for Glass {
    fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
        if hit.speed > self.holds {
            me.other(hit.other).kick(Vec3::Y);
            me.destroy();
        }
    }
}
```

At least one of the two needs a body. With **Trigger** turned on in its collider, others pass through an object, and it is told with `on_trigger_enter`. That is good for doors, lava, and the end of a level.

## Characters

A character has the form of its collider, usually a capsule. It walks over steps and slopes, slides along walls, stands on lifts, and pushes light things away. It does not know where to go, so a script tells it:

```rust
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Walks with W and S, and jumps.
    pub struct Hero {
        /// How fast it walks.
        #[range(0.0..=20.0)]
        #[unit("m/s")]
        speed: f32 = 4.0,
    }
}

impl Script for Hero {
    fn update(&mut self, me: &mut Me) {
        let held = |key| f32::from(u8::from(me.key(key)));
        let ahead = held(KeyCode::KeyW) - held(KeyCode::KeyS);
        me.go(Vec3::NEG_Z * ahead * self.speed);
        if me.key_pressed(KeyCode::Space) {
            me.jump(1.2);
        }
    }
}
```

`go` stays until you say something else. `jump` takes a height in metres, and works a moment too early or too late as well, because people are never exact.

Characters do not get `on_collision_enter` from walls, only from bodies that fall freely, and from triggers.

## Rays

A ray finds the first thing on a way: what a shot hits, or whether a guard sees the player.

```rust
use ae_gem_physics_client::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Says what is ahead of it.
    pub struct Guard {}
}

impl Script for Guard {
    fn fixed_update(&mut self, me: &mut Me) {
        let ahead = me.forward();
        if let Some(hit) = me.ray(ahead, 20.0) {
            let name = me.other(hit.entity).name().to_owned();
            log::info!("{name} is {:.1} m away", hit.distance);
        }
    }
}
```

## How much is possible

Measured on an Apple M4, with 60 ticks in a second, which leaves 16.7 ms for each:

| What | Time in a tick |
|---|---|
| 1,000 things that lie still | under 0.01 ms |
| 5,000 bodies that run and push each other | about 3 ms |
| 5,000 characters in one crowd | about 5 ms |

What costs time is what moves. Give a body only to what has to move, and use simple forms: **Box**, **Ball** and **Capsule** are the cheapest, **Hull** is good for things that fall, and the triangles of a model are for buildings and other things that stay.

## Not there yet

Joints, such as hinges and ropes, and land from the terrain gem as a collider.
