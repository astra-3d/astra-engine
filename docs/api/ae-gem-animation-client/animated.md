---
title: "Animated"
description: "Movements for Me, for objects with the part Animation."
kind: "trait"
package: "ae-gem-animation-client"
source: "gems/animation/client/src/part.rs"
generated: true
---

# Animated

```rust
use ae_gem_animation_client::Animated;
```

Movements for [`Me`](../ae-script/me.md), for objects with the part `Animation`. Names are those in the file of
the model, and large and small letters do not matter.

## What it needs

| Name | What it does |
|---|---|
| [`animate`](#animate) | Begins a movement. |
| [`walk_again`](#walk_again) | Stands, walks and runs by itself again. |
| [`animation`](#animation) | The name of the movement that it does. |
| [`is_animating`](#is_animating) | Whether it does this movement. |
| [`animation_part`](#animation_part) | How much of the movement is done, from 0 to 1, such as to know when a sword is in front. |
| [`set_animation_speed`](#set_animation_speed) | How fast the movement is. |

### animate

```rust
fn animate(&mut self, act: impl Into<Act>) -> bool
```

Begins a movement. `me.animate("Wave")` does it again and again, and
`me.animate(Act::once("Attack"))` once. False if the model has none with this name.

One that stands and walks by itself goes back to that after a movement that is done once.
One that is done again and again ends it, until [`walk_again`](animated.md#walk_again).

**Parameters**

- `act`: [`impl Into<Act>`](act.md)

**Returns** `bool`

### walk_again

```rust
fn walk_again(&mut self)
```

Stands, walks and runs by itself again.

### animation

```rust
fn animation(&self) -> Option<&str>
```

The name of the movement that it does.

**Returns** `Option<&str>`

### is_animating

```rust
fn is_animating(&self, motion: &str) -> bool
```

Whether it does this movement.

**Parameters**

- `motion`: `&str`

**Returns** `bool`

### animation_part

```rust
fn animation_part(&self) -> f32
```

How much of the movement is done, from 0 to 1, such as to know when a sword is in front.

**Returns** `f32`

### set_animation_speed

```rust
fn set_animation_speed(&mut self, speed: f32)
```

How fast the movement is. 1 is as in the file, and at 0 it freezes.

**Parameters**

- `speed`: `f32`
