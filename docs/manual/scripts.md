---
title: "Scripts"
description: "What objects do, written in Rust."
---

# Scripts

A script is a part that you write yourself. It belongs to an object, and the engine calls it at certain times.

## The first one

Click the button with the Rust sign in the project panel, or **Add a part**, **New script…** in the inspector. The editor writes the file and opens it in your own editor for code, which you choose in **Edit**, **Open scripts with**.

```rust
use astra_engine_client::prelude::*;

script! {
    /// Turns around the upright axis.
    pub struct Spin {
        /// How far it turns in a second.
        #[range(-360.0..=360.0)]
        #[unit("°")]
        speed: f32 = 90.0,
    }
}

impl Script for Spin {
    fn fixed_update(&mut self, me: &mut Me) {
        me.turn(Vec3::Y * self.speed * me.delta());
    }
}
```

Save it, and the editor takes over the change after some seconds. If there is a mistake, the console says where, and the editor goes on with the version before.

## Fields

The inspector shows every field with its description. `range` limits a number and `unit` is written behind it. The value after `=` is the default, which every object can change.

A field without a default is only for the script itself, and the inspector does not show it.

| Type | In the inspector |
|---|---|
| `f32` | A number |
| `i32`, `u32` | A whole number |
| `bool` | A switch |
| `String` | Text |
| `Vec3` | Three numbers |
| `Hue` | A colour |
| `Target` | Another object of the scene |

## Times

All of them are optional.

| Function | When |
|---|---|
| `start` | Once, before all others |
| `update` | In every frame. For what is seen, and for keys that were just pressed |
| `fixed_update` | In every tick, always after the same time. For everything that moves |
| `on_collision_enter`, `on_collision_exit` | It begins or stops to touch something solid |
| `on_trigger_enter`, `on_trigger_exit` | Something comes into a trigger or leaves it |
| `on_destroy` | It goes away |

If you know Unity: these are `Start`, `Update`, `FixedUpdate`, `OnCollisionEnter` and so on.

## What a script can do

`me` is the object and the way to everything else. [Its page](../api/ae-script/me.md) has all functions. Some of them:

```rust
use astra_engine_client::prelude::*;

script! {
    /// Leaves a copy of another object behind when somebody presses a key.
    pub struct Dropper {
        /// The name of the object that is copied.
        of: String = "Crate".into(),
    }
}

impl Script for Dropper {
    fn update(&mut self, me: &mut Me) {
        if me.key_pressed(KeyCode::KeyE) {
            let here = me.position();
            me.spawn(&self.of, here + Vec3::Y * 2.0);
        }
    }
}
```

- `me.other(entity)` is another object, with the same functions.
- `me.target(self.door)` is the object that was chosen for a field `door: Target = Target::NONE`. It stays right when that object gets another name.
- `me.find("Name")` looks for an object by its name. Do it in `start` and keep the result.
- `me.get::<C>()` and `me.get_mut::<C>()` reach the components of the engine.

[Physics](physics.md) has more functions, for speeds, pushes, walking and rays.

## Many objects

Scripts are made for ease and are still quick: 5,000 monsters with a script each are fine. For much work in each of very many things, write a system instead, which can use all cores. [`App`](../api/ae-app/app.md) says how to add one.
