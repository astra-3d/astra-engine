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
| [`walk_again`](#walk_again) | Ends what was begun with [`animate`](animated.md#animate): it stands, walks and runs by itself again, or does what its graph says. |
| [`animation`](#animation) | The name of the movement that it does. |
| [`is_animating`](#is_animating) | Whether it does this movement. |
| [`animation_part`](#animation_part) | How much of the movement is done, from 0 to 1, such as to know when a sword is in front. |
| [`set_animation_speed`](#set_animation_speed) | How fast the movement is. |
| [`set_animation_value`](#set_animation_value) | Sets a value of its graph: `me.set_animation_value("fear", 0.5)`. |
| [`switch_animation`](#switch_animation) | Turns a value of its graph on or off, which is 1 or 0: `me.switch_animation("armed", true)`. |
| [`animation_value`](#animation_value) | A value of its graph, also one that nobody sets, such as `speed`. |
| [`fire_animation`](#fire_animation) | Tells its graph that something happens now: `me.fire_animation("jump")`. |
| [`animation_state`](#animation_state) | The state in which a layer of its graph is. |
| [`animation_travel`](#animation_travel) | How far a movement that [travels](act.md#travels) has gone in the last tick, in metres in the world. |

### animate

```rust
fn animate(&mut self, act: impl Into<Act>) -> bool
```

Begins a movement. `me.animate("Wave")` does it again and again, and
`me.animate(Act::once("Attack"))` once. False if the model has none with this name.

One that stands and walks by itself, or has a graph, goes back to that after a movement
that is done once. One that is done again and again goes on until
[`walk_again`](animated.md#walk_again).

**Parameters**

- `act`: [`impl Into<Act>`](act.md)

**Returns** `bool`

### walk_again

```rust
fn walk_again(&mut self)
```

Ends what was begun with [`animate`](animated.md#animate): it stands, walks and runs by itself
again, or does what its graph says.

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

### set_animation_value

```rust
fn set_animation_value(&mut self, name: &str, value: f32) -> bool
```

Sets a value of its graph: `me.set_animation_value("fear", 0.5)`. False if it has no
graph, or none with this value.

**Parameters**

- `name`: `&str`
- `value`: `f32`

**Returns** `bool`

### switch_animation

```rust
fn switch_animation(&mut self, name: &str, is_on: bool) -> bool
```

Turns a value of its graph on or off, which is 1 or 0:
`me.switch_animation("armed", true)`. False if it has no graph, or none with this value.

**Parameters**

- `name`: `&str`
- `is_on`: `bool`

**Returns** `bool`

### animation_value

```rust
fn animation_value(&self, name: &str) -> Option<f32>
```

A value of its graph, also one that nobody sets, such as `speed`.

**Parameters**

- `name`: `&str`

**Returns** `Option<f32>`

### fire_animation

```rust
fn fire_animation(&mut self, name: &str) -> bool
```

Tells its graph that something happens now: `me.fire_animation("jump")`. False if it has
no graph, or none with this value.

**Parameters**

- `name`: `&str`

**Returns** `bool`

### animation_state

```rust
fn animation_state(&self, layer: usize) -> Option<&str>
```

The state in which a layer of its graph is. The first layer is 0.

**Parameters**

- `layer`: `usize`

**Returns** `Option<&str>`

### animation_travel

```rust
fn animation_travel(&self) -> Vec3
```

How far a movement that [travels](act.md#travels) has gone in the last tick, in metres in
the world. Ask for it once in each `fixed_update`, and go so far:
`me.walk(me.animation_travel())`.

**Returns** `Vec3`
