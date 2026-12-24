---
title: "ae-gem-animation-client"
description: "Characters that move: thousands of them on the GPU, with a part for scenes and functions for scripts."
source: "gems/animation/client"
generated: true
---

# ae-gem-animation-client

Characters that move.

An object with a model that has bones, and the part `Animation`, stands, walks and runs by how
fast it goes. Scripts do everything else with [`Animated`](animated.md):

```rust
use ae_gem_animation_client::{Act, Animated};
use astra_engine_client::prelude::*;

script! {
    /// Strikes with the left button of the mouse.
    struct Fighter {}
}
impl Script for Fighter {
    fn update(&mut self, me: &mut Me) {
        if me.button_pressed(MouseButton::Left) && !me.is_animating("Attack") {
            me.animate(Act::once("Attack").speed(1.2));
        }
    }
}
```

## Many characters

The GPU works out the bones, and only of those who can be seen. It is told when somebody
begins something else, and nothing while they go on. A movement goes over to the next one from
the pose that was shown last, so it can be interrupted at any time.
`cargo bench -p ae-gem-animation-client` measures it.

## Limits

Each character does one movement at a time. The body does not know about the ground yet, and
nothing can be held in a hand. In the editor a character stands as in its file until the game
runs. Shapes far away have as many triangles as near ones.

## Network

Nothing here is sent. See `ae-gem-animation`.

It also has everything of [ae-gem-animation](../ae-gem-animation/index.md).

## Structs

| Name | What it is |
|---|---|
| [`Act`](act.md) | A movement for [`Animated::animate`](animated.md#animate). |
| [`AnimationClientGem`](animationclientgem.md) | Lets characters move, and shows it. |
| [`Happened`](happened.md) | What scripts hear when a [moment](../ae-gem-animation/moment.md) of a graph comes, such as a foot that comes down. |

## Traits

| Name | What it is |
|---|---|
| [`Animated`](animated.md) | Movements for [`Me`](../ae-script/me.md), for objects with the part `Animation`. |

## Functions

### count

```rust
fn count(world: &World) -> usize
```

How many characters have bones on the GPU.

**Parameters**

- `world`: `&World`

**Returns** `usize`

## Constants

### ANIMATION

```rust
const ANIMATION: &str = "animation";
```

The key of the part that lets a model move.
