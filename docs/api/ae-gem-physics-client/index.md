---
title: "ae-gem-physics-client"
description: "Bodies and colliders of ae-gem-physics in scenes, in the editor and in scripts."
source: "gems/physics/client"
generated: true
---

# ae-gem-physics-client

Bodies and colliders of `ae_gem_physics` in scenes, in the editor and in scripts.

## Owns

- The parts `Body`, `Collider`, `Character` and `Joint`, so that a scene can have them. New
  shapes get a collider by themselves.
- A collider or a joint belongs to the body of the nearest object above it that has one.
- Scripts are told when their object touches another one, and [`Physical`](physical.md) gives them speed,
  pushes and rays.
- Bodies are drawn between ticks, so that they move smoothly.

```rust
use ae_gem_physics_client::{Physical, PhysicsClientGem};
use astra_engine_client::prelude::*;

script! {
    /// Jumps, and dies in lava.
    pub struct Hero {
        #[unit("m")]
        jump: f32 = 1.2,
    }
}

impl Script for Hero {
    fn update(&mut self, me: &mut Me) {
        let ahead = f32::from(u8::from(me.key(KeyCode::KeyW)));
        me.go(Vec3::NEG_Z * ahead * 4.0);
        if me.key_pressed(KeyCode::Space) {
            me.jump(self.jump);
        }
    }

    fn on_trigger_enter(&mut self, me: &mut Me, other: Entity) {
        if me.other(other).name() == "Lava" {
            me.destroy();
        }
    }
}

let mut app = App::new();
app.add_gem(PhysicsClientGem).add_script::<Hero>();
```

A game for one player is best with 60 ticks in a second
(`App::set_tick_rate`), because keys then reach bodies sooner.

## Network

Nothing. See `ae_gem_physics`.

It also has everything of [ae-gem-physics](../ae-gem-physics/index.md).

## Structs

| Name | What it is |
|---|---|
| [`PhysicsClientGem`](physicsclientgem.md) | [`PhysicsGem`](../ae-gem-physics/physicsgem.md), with everything that scenes, the editor and scripts need. |

## Traits

| Name | What it is |
|---|---|
| [`Physical`](physical.md) | Physics for [`Me`](../ae-script/me.md). |
| [`PhysicalOne`](physicalone.md) | What of [`Physical`](physical.md) there is for [`One`](../ae-script/one.md) of a crowd. |

## Constants

### BODY

```rust
const BODY: &str = "body";
```

The key of the part that lets an object move.

### CHARACTER

```rust
const CHARACTER: &str = "character";
```

The key of the part that lets an object walk.

### COLLIDER

```rust
const COLLIDER: &str = "collider";
```

The key of the part that others cannot pass.

### JOINT

```rust
const JOINT: &str = "joint";
```

The key of the part that holds a body to another one.
