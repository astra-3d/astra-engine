---
title: "Animator"
description: "The movement of an entity."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/animator.rs"
generated: true
---

# Animator

```rust
use ae_gem_animation::Animator;
```

The movement of an entity.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Does the first movement of a file again and again, from `now` on, in [`seconds`](index.md#seconds). |
| [`motions`](#motions) | Its skeleton and all that it can do. |
| [`motion`](#motion) | The number of the movement that it does. |
| [`speed`](#speed) | How fast the movement is. |
| [`is_loop`](#is_loop) | Whether the movement begins again at its end. |
| [`start`](#start) | When the movement began, in [`seconds`](index.md#seconds). |
| [`fade`](#fade) | Since when it goes over to this movement, and how many seconds that takes. |
| [`repeat`](#repeat) | Does a movement again and again. |
| [`once`](#once) | Does a movement once, and then what it did before. |
| [`go_over`](#go_over) | Like [`repeat`](animator.md#repeat), but the feet stay in step: it goes on at the same part of the new movement. |
| [`begin_at`](#begin_at) | Sets when the movement began, in [`seconds`](index.md#seconds), so that many who begin together do not all move as one. |
| [`set_speed`](#set_speed) | Changes how fast the movement is, from the part at which it is now. |
| [`part`](#part) | How much of the movement is done, from 0 to 1. |
| [`left`](#left) | How many seconds are left of a movement that is done once. |
| [`pose`](#pose) | The places of all joints at a time, seen from the model, without the short time in which it goes over from the movement before. |

### new

```rust
fn new(motions: Arc<Motions>, now: f64) -> Self
```

Does the first movement of a file again and again, from `now` on, in [`seconds`](index.md#seconds).

**Parameters**

- `motions`: [`Arc<Motions>`](motions.md)
- `now`: `f64`

**Returns** `Self`

### motions

```rust
fn motions(&self) -> &Arc<Motions>
```

Its skeleton and all that it can do.

**Returns** [`&Arc<Motions>`](motions.md)

### motion

```rust
fn motion(&self) -> usize
```

The number of the movement that it does.

**Returns** `usize`

### speed

```rust
fn speed(&self) -> f32
```

How fast the movement is. 1 is as in the file, and less than 0 is backwards.

**Returns** `f32`

### is_loop

```rust
fn is_loop(&self) -> bool
```

Whether the movement begins again at its end.

**Returns** `bool`

### start

```rust
fn start(&self) -> f64
```

When the movement began, in [`seconds`](index.md#seconds).

**Returns** `f64`

### fade

```rust
fn fade(&self) -> (f64, f32)
```

Since when it goes over to this movement, and how many seconds that takes.

**Returns** `(f64, f32)`

### repeat

```rust
fn repeat(&mut self, motion: usize, now: f64, speed: f32, fade: f32)
```

Does a movement again and again. `fade` is how many seconds it takes to go over to it.
Nothing happens if it does that already.

**Parameters**

- `motion`: `usize`
- `now`: `f64`
- `speed`: `f32`
- `fade`: `f32`

### once

```rust
fn once(&mut self, motion: usize, now: f64, speed: f32, fade: f32)
```

Does a movement once, and then what it did before.

**Parameters**

- `motion`: `usize`
- `now`: `f64`
- `speed`: `f32`
- `fade`: `f32`

### go_over

```rust
fn go_over(&mut self, motion: usize, now: f64, speed: f32, fade: f32)
```

Like [`repeat`](animator.md#repeat), but the feet stay in step: it goes on at the same part of
the new movement.

**Parameters**

- `motion`: `usize`
- `now`: `f64`
- `speed`: `f32`
- `fade`: `f32`

### begin_at

```rust
fn begin_at(&mut self, start: f64)
```

Sets when the movement began, in [`seconds`](index.md#seconds), so that many who begin together do not all
move as one.

**Parameters**

- `start`: `f64`

### set_speed

```rust
fn set_speed(&mut self, speed: f32, now: f64)
```

Changes how fast the movement is, from the part at which it is now.

**Parameters**

- `speed`: `f32`
- `now`: `f64`

### part

```rust
fn part(&self, now: f64) -> f64
```

How much of the movement is done, from 0 to 1.

**Parameters**

- `now`: `f64`

**Returns** `f64`

### left

```rust
fn left(&self, now: f64) -> Option<f64>
```

How many seconds are left of a movement that is done once. None for one that repeats.

**Parameters**

- `now`: `f64`

**Returns** `Option<f64>`

### pose

```rust
fn pose(&self, now: f64, into: &mut Vec<Spot>)
```

The places of all joints at a time, seen from the model, without the short time in which
it goes over from the movement before. `into` is emptied first.

**Parameters**

- `now`: `f64`
- `into`: [`&mut Vec<Spot>`](spot.md)

## Traits

`Clone`, `Component`, `Debug`
