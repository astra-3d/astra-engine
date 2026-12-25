---
title: "Steps"
description: "The way from the steps of a script to the script, for Me::steps."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/steps.rs"
generated: true
---

# Steps

```rust
use astra_engine::prelude::*;
```

The way from the steps of a script to the script, for [`Me::steps`](me.md#steps). Every function has to be
followed by `.await`. A copy of it goes into `async` functions of your own.

## Functions

| Name | What it does |
|---|---|
| [`act`](#act) | Does something with the script and its object, at once, and gives back what that gives. |
| [`wait`](#wait) | Waits for some seconds of the game. |
| [`wait_real`](#wait_real) | Waits for some seconds as a clock shows them, also while the game is paused. |
| [`next_tick`](#next_tick) | Waits until the next tick. |
| [`next_frame`](#next_frame) | Waits until the next frame, also while the game is paused. |
| [`until`](#until) | Goes on as soon as something is true. |
| [`over`](#over) | Does something in every frame for some seconds, such as opening. |
| [`hear`](#hear) | Waits until something of a type is said to the object, or to everybody, as with [`Me::send`](me.md#send), and gives a copy of it. |
| [`hear_within`](#hear_within) | The same, but no longer than some seconds. |
| [`load_scene`](#load_scene) | Reads another scene of the project while the game goes on, as [`Me::load_scene`](me.md#load_scene), and waits until it is there. |
| [`work`](#work) | Lets another thread calculate something that takes long, such as a map, while the game goes on, and gives what comes out. |

### act

```rust
async fn act<R: Send + 'static>(
    &self,
    act: impl FnOnce(&mut S, &mut Me<'_>) -> R + Send + 'static,
) -> R
```

Does something with the script and its object, at once, and gives back what that gives.

What the function takes along has to be its own, so write `move` before it to use
values from the steps before.

**Parameters**

- `act`: [`impl FnOnce(&mut S, &mut Me<'_>) -> R + Send + 'static`](me.md)

**Returns** `R`

### wait

```rust
async fn wait(&self, seconds: f32)
```

Waits for some seconds of the game. They are longer in slow motion, and do not pass while
the game is paused. At least until the next tick.

**Parameters**

- `seconds`: `f32`

### wait_real

```rust
async fn wait_real(&self, seconds: f32)
```

Waits for some seconds as a clock shows them, also while the game is paused. For menus.

**Parameters**

- `seconds`: `f32`

### next_tick

```rust
async fn next_tick(&self)
```

Waits until the next tick.

### next_frame

```rust
async fn next_frame(&self)
```

Waits until the next frame, also while the game is paused. A server has no frames.

### until

```rust
async fn until(&self, is_so: impl FnMut(&mut S, &mut Me<'_>) -> bool + Send + 'static)
```

Goes on as soon as something is true. It is asked now, and then in every tick, so for what
somebody tells, [`hear`](steps.md#hear) is better.

**Parameters**

- `is_so`: [`impl FnMut(&mut S, &mut Me<'_>) -> bool + Send + 'static`](me.md)

### over

```rust
async fn over(
    &self,
    seconds: f32,
    act: impl FnMut(&mut S, &mut Me<'_>, f32) + Send + 'static,
)
```

Does something in every frame for some seconds, such as opening. It is told how much of
the time has passed, from 0 to 1, and the last time it is exactly 1. As
[`Me::over`](me.md#over), but the steps go on after it. A server has no frames, and there it is only
called at the end.

**Parameters**

- `seconds`: `f32`
- `act`: [`impl FnMut(&mut S, &mut Me<'_>, f32) + Send + 'static`](me.md)

### hear

```rust
async fn hear<M: Clone + Send + Sync + 'static>(&self) -> M
```

Waits until something of a type is said to the object, or to everybody, as with
[`Me::send`](me.md#send), and gives a copy of it. What was said before does not count.

**Returns** `M`

### hear_within

```rust
async fn hear_within<M: Clone + Send + Sync + 'static>(&self, seconds: f32) -> Option<M>
```

The same, but no longer than some seconds. Nothing if nobody has said it by then.

**Parameters**

- `seconds`: `f32`

**Returns** `Option<M>`

### load_scene

```rust
async fn load_scene(&self, path: &str) -> bool
```

Reads another scene of the project while the game goes on, as [`Me::load_scene`](me.md#load_scene), and waits
until it is there. False if it cannot be used.

```rust
use ae_script::{Me, ScenePath, Script, Steps, script};

script! {
    /// Goes to the next level without a pause.
    pub struct Exit {
        next: ScenePath = ScenePath::NONE,
    }
}

impl Script for Exit {
    fn start(&mut self, me: &mut Me) {
        let next = self.next.0.clone();
        me.steps(|it: Steps<Self>| async move {
            if it.load_scene(&next).await {
                it.act(move |_, me| me.open_scene(&next)).await;
            }
        });
    }
}
```

**Parameters**

- `path`: `&str`

**Returns** `bool`

### work

```rust
async fn work<T: Send + 'static>(&self, work: impl FnOnce() -> T + Send + 'static) -> T
```

Lets another thread calculate something that takes long, such as a map, while the game
goes on, and gives what comes out. It cannot see the world: give it what it needs.

**Parameters**

- `work`: `impl FnOnce() -> T + Send + 'static`

**Returns** `T`

## Traits

`Clone`
