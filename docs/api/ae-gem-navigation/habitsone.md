---
title: "HabitsOne"
description: "The same as Habits, for One of a crowd."
kind: "trait"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/habit.rs"
generated: true
---

# HabitsOne

```rust
use ae_gem_navigation::HabitsOne;
```

The same as [`Habits`](habits.md), for [`One`](../ae-script/one.md) of a crowd.

## What it needs

| Name | What it does |
|---|---|
| [`patrol`](#patrol) | Walks from one place to the next, as [`Habits::patrol`](habits.md#patrol) does. |
| [`wander`](#wander) | Strolls about, as [`Habits::wander`](habits.md#wander) does. |
| [`flee`](#flee) | Runs away from somebody, as [`Habits::flee`](habits.md#flee) does. |
| [`keep_distance`](#keep_distance) | Stays between two distances, as [`Habits::keep_distance`](habits.md#keep_distance) does. |
| [`nearby`](#nearby) | All places that it can walk to, as [`Habits::nearby`](habits.md#nearby) gives them. |

### patrol

```rust
fn patrol(&mut self, places: &[Vec3], speed: f32, rest: f32)
```

Walks from one place to the next, as [`Habits::patrol`](habits.md#patrol) does.

**Parameters**

- `places`: `&[Vec3]`
- `speed`: `f32`
- `rest`: `f32`

### wander

```rust
fn wander(&mut self, middle: Vec3, radius: f32, speed: f32)
```

Strolls about, as [`Habits::wander`](habits.md#wander) does.

**Parameters**

- `middle`: `Vec3`
- `radius`: `f32`
- `speed`: `f32`

### flee

```rust
fn flee(&mut self, from: Entity, far: f32, speed: f32) -> bool
```

Runs away from somebody, as [`Habits::flee`](habits.md#flee) does.

**Parameters**

- `from`: `Entity`
- `far`: `f32`
- `speed`: `f32`

**Returns** `bool`

### keep_distance

```rust
fn keep_distance(&mut self, other: Entity, near: f32, far: f32, speed: f32) -> bool
```

Stays between two distances, as [`Habits::keep_distance`](habits.md#keep_distance) does.

**Parameters**

- `other`: `Entity`
- `near`: `f32`
- `far`: `f32`
- `speed`: `f32`

**Returns** `bool`

### nearby

```rust
fn nearby(&self, reach: f32) -> Option<Vec<Nearby>>
```

All places that it can walk to, as [`Habits::nearby`](habits.md#nearby) gives them.

**Parameters**

- `reach`: `f32`

**Returns** [`Option<Vec<Nearby>>`](nearby.md)
