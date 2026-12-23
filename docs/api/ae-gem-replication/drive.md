---
title: "Drive"
description: "How something moves that a player controls."
kind: "trait"
package: "ae-gem-replication"
source: "gems/replication/shared/src/drive.rs"
generated: true
---

# Drive

```rust
use ae_gem_replication::Drive;
```

How something moves that a player controls. The component holds what the next step depends
on besides the [`Body`](body.md), such as the speed of a fall.

Server and client run the same code. The client also runs it again for ticks that have
passed, so a step must depend on nothing but what it is given. It cannot change anything
else: `World` can only be read.

```rust
use ae_gem_replication::{Body, Drive};
use astra_engine::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Component, Clone, Default, Serialize, Deserialize)]
struct Walker {
    fall: f32,
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Keys {
    way: Vec2Bytes,
    jump: bool,
}

/// Whole numbers cannot be endless or not a number.
type Vec2Bytes = [i8; 2];

impl Drive for Walker {
    type Input = Keys;
    type World = ();

    fn check(input: Keys) -> Keys {
        input
    }

    fn held(input: &Keys) -> Keys {
        Keys { jump: false, ..input.clone() }
    }

    fn step(&mut self, body: &mut Body, input: &Keys, _: &(), seconds: f32) {
        let way = Vec3::from([input.way[0].into(), 0.0, input.way[1].into()]) / 127.0;
        // However it was sent, nobody walks faster than this.
        let mut way = way.clamp_length_max(1.0) * 5.0;
        let height = body.position.local.y;
        self.fall = if height > 0.0 { self.fall - 9.81 * seconds } else { 0.0 };
        if input.jump && height <= 0.0 {
            self.fall = 4.0;
        }
        way.y = self.fall;
        body.position = body.position + way * seconds;
        body.position.local.y = body.position.local.y.max(0.0);
    }
}
```

## What it needs

| Name | What it does |
|---|---|
| [`Input`](#input) | What the player does in one tick. |
| [`World`](#world) | What a step looks at besides, such as the height of the land. |
| [`check`](#check) | Makes an input safe. |
| [`held`](#held) | What goes on when no new input is there: a key stays pressed, but a jump is over. |
| [`step`](#step) | Moves it for one tick. |

### Input

```rust
type Input;
```

What the player does in one tick. Keep it small: each is sent four times.

### World

```rust
type World;
```

What a step looks at besides, such as the height of the land. Queries in it must not
contain what drives, for example with `Without<Self>`.

### check

```rust
fn check(input: Self::Input) -> Self::Input
```

Makes an input safe. A client can send anything that the type can hold, also numbers
that are endless or not numbers.

**Parameters**

- `input`: `Self::Input`

**Returns** `Self::Input`

### held

```rust
fn held(input: &Self::Input) -> Self::Input
```

What goes on when no new input is there: a key stays pressed, but a jump is over.

**Parameters**

- `input`: `&Self::Input`

**Returns** `Self::Input`

### step

```rust
fn step(
    &mut self,
    body: &mut Body,
    input: &Self::Input,
    world: &SystemParamItem<'_, '_, Self::World>,
    seconds: f32,
)
```

Moves it for one tick.

**Parameters**

- `body`: [`&mut Body`](body.md)
- `input`: `&Self::Input`
- `world`: `&SystemParamItem<'_, '_, Self::World>`
- `seconds`: `f32`
