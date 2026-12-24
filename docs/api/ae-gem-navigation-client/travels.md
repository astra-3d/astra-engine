---
title: "Travels"
description: "Finding ways, for Me."
kind: "trait"
package: "ae-gem-navigation-client"
source: "gems/navigation/client/src/lib.rs"
generated: true
---

# Travels

```rust
use ae_gem_navigation_client::Travels;
```

Finding ways, for [`Me`](../ae-script/me.md). It works on objects with a character.

## What it needs

| Name | What it does |
|---|---|
| [`go_to`](#go_to) | Walks to a place, round everything that is in the way, at a speed in m/s. |
| [`go_after`](#go_after) | Walks after another object, wherever that goes, until it is 1 m away. |
| [`stop_going`](#stop_going) | Stops, and forgets where it wanted to go. |
| [`has_arrived`](#has_arrived) | Whether it is where it was sent. |
| [`going`](#going) | How it goes on. |

### go_to

```rust
fn go_to(&mut self, place: Vec3, speed: f32)
```

Walks to a place, round everything that is in the way, at a speed in m/s. It goes on by
itself, so once is enough.

**Parameters**

- `place`: `Vec3`
- `speed`: `f32`

### go_after

```rust
fn go_after(&mut self, other: Entity, speed: f32)
```

Walks after another object, wherever that goes, until it is 1 m away. When the other one
goes on, so does this one.

**Parameters**

- `other`: `Entity`
- `speed`: `f32`

### stop_going

```rust
fn stop_going(&mut self)
```

Stops, and forgets where it wanted to go.

### has_arrived

```rust
fn has_arrived(&self) -> bool
```

Whether it is where it was sent. For somebody who hunts: whether it is near enough.

**Returns** `bool`

### going

```rust
fn going(&self) -> Option<Going>
```

How it goes on. Nothing if it was not sent anywhere.

**Returns** [`Option<Going>`](../ae-gem-navigation/going.md)
