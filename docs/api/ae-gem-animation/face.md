---
title: "Face"
description: "The shapes of an entity with an Animator whose model has some."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/face.rs"
generated: true
---

# Face

```rust
use ae_gem_animation::Face;
```

The shapes of an entity with an [`Animator`](animator.md) whose model has some.

First comes what its movements say, then what was [set](face.md#set), and then the eyes blink.
It is worked out after each tick, and only while somebody is near enough to see it.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | The face of a model, at rest. |
| [`set_blinks`](#set_blinks) | Lets the eyes blink by themselves, or no longer. |
| [`set`](#set) | Shows so much of a shape, from 0 to 1, whatever the movements say. |
| [`free`](#free) | Gives a shape back to the movements, in some seconds. |
| [`hold`](#hold) | Shows so much of each of [`Motions::shapes`](motions.md#shapes) and nothing else, until it is called with None. |
| [`get`](#get) | How much of a shape is seen. |
| [`weights`](#weights) | How much of each of [`Motions::shapes`](motions.md#shapes) was seen after the last two ticks. |
| [`motions`](#motions) | The names of its shapes, with the movements. |
| [`is_watched`](#is_watched) | Whether it is worked out. |
| [`set_watched`](#set_watched) | Says whether anybody is near enough to see the face. |

### new

```rust
fn new(motions: Arc<Motions>) -> Self
```

The face of a model, at rest.

**Parameters**

- `motions`: [`Arc<Motions>`](motions.md)

**Returns** `Self`

### set_blinks

```rust
fn set_blinks(&mut self, chance: Option<u32>) -> bool
```

Lets the eyes blink by themselves, or no longer. `chance` is another number for everybody,
so that not all blink at once. False if it has no shapes that close the eyes.

**Parameters**

- `chance`: `Option<u32>`

**Returns** `bool`

### set

```rust
fn set(&mut self, name: &str, value: f32, seconds: f32) -> bool
```

Shows so much of a shape, from 0 to 1, whatever the movements say. It goes there in some
seconds. [`Motions::shape`](motions.md#shape) says which names are the same. False if there is none.

**Parameters**

- `name`: `&str`
- `value`: `f32`
- `seconds`: `f32`

**Returns** `bool`

### free

```rust
fn free(&mut self, name: &str, seconds: f32)
```

Gives a shape back to the movements, in some seconds. All of them, if the name is empty.

**Parameters**

- `name`: `&str`
- `seconds`: `f32`

### hold

```rust
fn hold(&mut self, weights: Option<&[f32]>)
```

Shows so much of each of [`Motions::shapes`](motions.md#shapes) and nothing else, until it is called with
None. That is for tools in which a face is made.

**Parameters**

- `weights`: `Option<&[f32]>`

### get

```rust
fn get(&self, name: &str) -> Option<f32>
```

How much of a shape is seen. None if there is none with this name.

**Parameters**

- `name`: `&str`

**Returns** `Option<f32>`

### weights

```rust
fn weights(&self) -> [&[f32]; 2]
```

How much of each of [`Motions::shapes`](motions.md#shapes) was seen after the last two ticks.

**Returns** `[&[f32]; 2]`

### motions

```rust
fn motions(&self) -> &Arc<Motions>
```

The names of its shapes, with the movements.

**Returns** [`&Arc<Motions>`](motions.md)

### is_watched

```rust
fn is_watched(&self) -> bool
```

Whether it is worked out.

**Returns** `bool`

### set_watched

```rust
fn set_watched(&mut self, is_watched: bool)
```

Says whether anybody is near enough to see the face. A server never is.

**Parameters**

- `is_watched`: `bool`

## Traits

`Clone`, `Component`, `Debug`
