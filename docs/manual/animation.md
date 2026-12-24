---
title: "Animation"
description: "Characters that stand, walk, run and strike."
---

# Animation

A model with bones moves if its object has the part `Animation` beside its shape. The project needs the gem:

```rust
use ae_gem_animation_client::AnimationClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(AnimationClientGem);
```

The model is a `.glb` or `.gltf` file with a skeleton and its movements in one file, as Blender exports it. `models/mannequin.glb` of the example project is one: a mannequin with 46 movements by Quaternius, free for everything (CC0). Its movements do for a first version of most games.

## Walking by itself

By default a character looks at how fast it goes, and stands, walks or runs. The movement is as fast as the feet have to be, so they do not slide. It does not matter who moves the object: a script, physics, or something that it is inside of.

The part has the names of the three movements. `Idle`, `Walk` and `Run` are found by themselves, also as `Armature|Walk` or `Walk_Loop`. The mannequin runs with `Jog_Fwd`. Models look along -Z, the blue arrow backwards.

## From scripts

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Strikes with the left button of the mouse, and dances with T.
    pub struct Fighter {
        has_hit: bool,
    }
}

impl Script for Fighter {
    fn update(&mut self, me: &mut Me) {
        let strikes = me.is_animating("Punch_Cross");
        if me.button_pressed(MouseButton::Left) && !strikes {
            // Once, and then it does again what it did before.
            me.animate(Act::once("Punch_Cross").speed(1.2).fade(0.08));
            self.has_hit = false;
        }
        // The fist is in front in the middle of the movement.
        if strikes && !self.has_hit && me.animation_part() > 0.33 {
            self.has_hit = true;
            log::info!("hit");
        }
        if me.key_pressed(KeyCode::KeyT) {
            // Again and again, until something else begins.
            me.animate("Dance");
        }
        if me.key_pressed(KeyCode::KeyG) {
            me.walk_again();
        }
    }
}
```

[`Animated`](../api/ae-gem-animation-client/part.md) has all of it. A movement can be interrupted at any time and goes over softly to the next one.

## Many characters

The graphics card works out the bones, and only of those who can be seen. Copies of one model share everything. `scenes/crowd.ascene` of the example project has 2,000 people who stroll around, and a hero to walk among them.

## Limits

One movement at a time: nobody can walk with the legs and wave with an arm yet. Feet do not know about slopes, and nothing can be held in a hand. [The plan](../animation.md) says what comes next. In the editor a character stands as in its file until the game runs.
