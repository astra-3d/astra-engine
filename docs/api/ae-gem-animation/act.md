---
title: "Act"
description: "A movement for Animated::animate."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/part.rs"
generated: true
---

# Act

```rust
use ae_gem_animation::Act;
```

A movement for [`Animated::animate`](animated.md#animate).

```rust
use ae_gem_animation::Act;

let blow = Act::once("Attack").speed(1.3).fade(0.08);
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Again and again, until something else begins. |
| [`once`](#once) | Once. |
| [`speed`](#speed) | How fast it is. |
| [`fade`](#fade) | How many seconds it takes to go over to it. |
| [`only`](#only) | Only a joint of the skeleton and all below it, such as an arm that strikes while the legs walk on. |
| [`travels`](#travels) | The shape stays where it is, and [`Animated::animation_travel`](animated.md#animation_travel) says how far the movement goes. |
| [`mirrored`](#mirrored) | Left and right change places: a blow with the right hand is one with the left. |
| [`starts_at`](#starts_at) | Leaves out the beginning of the movement, up to this part of it, from 0 to 1. |
| [`ends_at`](#ends_at) | Leaves out its end, from this part of it on. |
| [`then`](#then) | Does another movement afterwards, with the same part of the body: at the end, or after one that is done again and again with [`next_animation`](animated.md#next_animation). |
| [`arrives`](#arrives) | Lets the body be at a place in the world when so much of the movement is done, from 0 to 1, such as the edge that it climbs, or in front of somebody whom it strikes. |
| [`facing`](#facing) | Lets it look in a direction when it [arrives](act.md#arrives). |

### new

```rust
fn new(motion: impl Into<String>) -> Self
```

Again and again, until something else begins.

**Parameters**

- `motion`: `impl Into<String>`

**Returns** `Self`

### once

```rust
fn once(motion: impl Into<String>) -> Self
```

Once. Then it does again what it did before.

**Parameters**

- `motion`: `impl Into<String>`

**Returns** `Self`

### speed

```rust
fn speed(self, speed: f32) -> Self
```

How fast it is. 2 is twice as fast, and less than 0 is backwards.

**Parameters**

- `speed`: `f32`

**Returns** `Self`

### fade

```rust
fn fade(self, seconds: f32) -> Self
```

How many seconds it takes to go over to it.

**Parameters**

- `seconds`: `f32`

**Returns** `Self`

### only

```rust
fn only(self, joint: impl Into<String>) -> Self
```

Only a joint of the skeleton and all below it, such as an arm that strikes while the legs
walk on. Several parts can do something at the same time.

**Parameters**

- `joint`: `impl Into<String>`

**Returns** `Self`

### travels

```rust
fn travels(self) -> Self
```

The shape stays where it is, and [`Animated::animation_travel`](animated.md#animation_travel) says how far the movement
goes. That is for movements that go away from their object, such as some rolls and blows.

**Returns** `Self`

### mirrored

```rust
fn mirrored(self) -> Self
```

Left and right change places: a blow with the right hand is one with the left.

**Returns** `Self`

### starts_at

```rust
fn starts_at(self, part: f32) -> Self
```

Leaves out the beginning of the movement, up to this part of it, from 0 to 1.

**Parameters**

- `part`: `f32`

**Returns** `Self`

### ends_at

```rust
fn ends_at(self, part: f32) -> Self
```

Leaves out its end, from this part of it on. A movement that is done again and again
repeats what is between [`starts_at`](act.md#starts_at) and this, such as a bow that is
held drawn.

**Parameters**

- `part`: `f32`

**Returns** `Self`

### then

```rust
fn then(self, next: Act) -> Self
```

Does another movement afterwards, with the same part of the body: at the end, or after one
that is done again and again with [`next_animation`](animated.md#next_animation). It has its own
speed and fade.

```rust
use ae_gem_animation::Act;

// Draws a bow, holds it, and shoots with `me.next_animation()`.
let shot = Act::once("Bow").ends_at(0.4)
    .then(Act::new("Bow").starts_at(0.4).ends_at(0.5))
    .then(Act::once("Bow").starts_at(0.5));
```

**Parameters**

- `next`: [`Act`](act.md)

**Returns** `Self`

### arrives

```rust
fn arrives(self, place: Position, by: f32) -> Self
```

Lets the body be at a place in the world when so much of the movement is done, from 0 to
1, such as the edge that it climbs, or in front of somebody whom it strikes.
[`Animated::animation_travel`](animated.md#animation_travel) says how far to go in each tick, as with
[`travels`](act.md#travels), but longer or shorter steps so that it fits.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `by`: `f32`

**Returns** `Self`

### facing

```rust
fn facing(self, direction: Vec3) -> Self
```

Lets it look in a direction when it [arrives](act.md#arrives).
[`Animated::animation_turn`](animated.md#animation_turn) says how far to turn in each tick.

**Parameters**

- `direction`: `Vec3`

**Returns** `Self`

## Traits

`Clone`, `Debug`, `From`, `PartialEq`
