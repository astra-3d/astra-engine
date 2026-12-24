---
title: "Physics"
description: "Things that fall and collide, characters, and rays."
---

# Physics

Physics is a gem, so a game has it only if it asks for it:

```rust
use ae_gem_physics::PhysicsGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(PhysicsGem)
    .set_tick_rate(TickRate::new(60).unwrap());
```

A game for one player is best with 60 ticks in a second, as here. The same gem runs on a server without graphics.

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

[`Physical`](../api/ae-gem-physics/physical.md) gives `me` the functions for physics:

```rust
use ae_gem_physics::Physical;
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
use ae_gem_physics::Physical;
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
use ae_gem_physics::Physical;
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

## Joints

The **Joint** part holds a body to another object, or to the world if you choose none.

| Kind | For |
|---|---|
| Hinge | Doors, wheels, bridges. It turns around its axis |
| Ball | Chains and lamps. It turns in every way |
| Socket | Shoulders and hips. It leans and twists only so far |
| Slider | Drawers and lifts. It goes along its axis |
| Fixed | Things that are glued together, until they break |
| Rope | Holds back only when it is tight |
| Spring | Pulls and pushes until it has its length |

Put everything where it belongs first, as a joint keeps what it finds. The simplest way to make a door:

1. A box with a **Body**.
2. An empty object inside of it, at the side where the hinge is, with a **Joint**. Its outline shows the axis, and how far the door can turn.
3. If the door has a frame, leave a small gap. Walls always collide.

With a **Strength**, a hinge or slider has a motor. Without a speed it is a brake, so that a door does not swing for ever. With **Breaks at**, a joint is gone once something pulls too hard.

A script can use them too:

```rust
use ae_gem_physics::Physical;
use astra_engine_client::prelude::*;

script! {
    /// Drops what hangs on something, or lets its motor run.
    pub struct Lever {
        /// The object with the joint.
        what: Target = Target::NONE,
        /// How fast its motor runs from now on.
        #[range(-360.0..=360.0)]
        #[unit("°/s")]
        speed: f32 = 45.0,
    }
}

impl Script for Lever {
    fn update(&mut self, me: &mut Me) {
        let Some(what) = me.target(self.what) else {
            return;
        };
        if me.key_pressed(KeyCode::KeyE) {
            me.other(what).run_motor(self.speed);
        }
        if me.key_pressed(KeyCode::KeyQ) {
            me.other(what).let_go();
        }
    }
}
```

`scenes/playground.ascene` of the example project has a gate, a bridge, a wrecking ball, a carousel and a spring.

## Land

Land of the terrain gem becomes solid with the feature `physics` of `ae-gem-terrain`, or of `ae-gem-terrain-client`:

```rust,ignore
app.add_gem(PhysicsGem)
    .add_gem(SolidLandGem::new(land.clone()))
    .add_gem(TerrainGem::new(land));
```

It is solid only around bodies, wherever in the world they are, and loads by itself. The editor cannot show land yet. To walk over hills with 2,000 others:

```sh
cargo run --release -p ae-gem-terrain-client --features physics --example walk
```

## Rays

A ray finds the first thing on a way: what a shot hits, or whether a guard sees the player.

```rust
use ae_gem_physics::Physical;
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

`me.pointed(100.0)` is the same from the camera through the mouse, and `me.around(5.0)` gives everything in a ball. When you need more than that, begin with `me.cast` and say what kind of ray it is:

```rust
use ae_gem_physics::Casts;
use astra_engine_client::prelude::*;

script! {
    /// Shoots at whatever is ahead, over the heads of its friends.
    pub struct Archer {}
}

impl Script for Archer {
    fn fixed_update(&mut self, me: &mut Me) {
        let eyes = me.position() + Vec3::Y * 0.7;
        let shot = me.cast(me.forward(), 40.0).from(eyes).thick(0.1);
        if let Some(hit) = shot.skip::<Archer>().shown().first() {
            me.other(hit.entity).destroy();
        }
    }
}
```

| | |
|---|---|
| `me.cast(way, reach)`, `me.cast_to(place)` | Along a way, or to a place |
| `.from(place)` | Begins somewhere else, such as at the eyes |
| `.thick(0.2)` | A ball flies instead of a thin ray, so it does not miss narrowly |
| `.through(other)` | Passes through one more object |
| `.skip::<Archer>()`, `.only::<Monster>()` | Passes through all with a script, or meets only those |
| `.walls()` | Meets only floors, walls, doors and lifts |
| `.triggers()` | Meets triggers too |
| `.shown()` | Draws the ray over the game in the editor: green if nothing is in the way, otherwise red |
| `.first()`, `.all()`, `.is_clear()` | The nearest hit, all hits in order, or whether there is none |

All of this also works in `crowd_update`, where thousands ask at the same time.

## How much is possible

Measured on an Apple M4, with 60 ticks in a second, which leaves 16.7 ms for each:

| What | Time in a tick |
|---|---|
| 1,000 things that lie still | under 0.01 ms |
| 5,000 bodies that run and push each other | about 3 ms |
| 5,000 characters in one crowd, on a floor or on hills | about 5 ms |
| 1,000 chains of 10 links that swing | about 3.5 ms |

What costs time is what moves. Give a body only to what has to move, and use simple forms: **Box**, **Ball** and **Capsule** are the cheapest, **Hull** is good for things that fall, and the triangles of a model are for buildings and other things that stay.

## Not there yet

Ropes that are seen as ropes, land in the editor, and vehicles.
