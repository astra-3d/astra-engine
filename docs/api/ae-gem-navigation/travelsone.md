---
title: "TravelsOne"
description: "What of Travels there is for One of a crowd."
kind: "trait"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/travel.rs"
generated: true
---

# TravelsOne

```rust
use ae_gem_navigation::TravelsOne;
```

What of [`Travels`](travels.md) there is for [`One`](../ae-script/one.md) of a crowd.

## What it needs

| Name | What it does |
|---|---|
| [`go_to`](#go_to) | Walks to a place, as [`Travels::go_to`](travels.md#go_to) does. |
| [`go_after`](#go_after) | Walks after another object, as [`Travels::go_after`](travels.md#go_after) does. |
| [`stop_going`](#stop_going) | Stops, and forgets where it wanted to go. |
| [`has_arrived`](#has_arrived) | Whether it is where it was sent. |
| [`going`](#going) | How it goes on. |

### go_to

```rust
fn go_to(&mut self, place: Vec3, speed: f32)
```

Walks to a place, as [`Travels::go_to`](travels.md#go_to) does.

**Parameters**

- `place`: `Vec3`
- `speed`: `f32`

### go_after

```rust
fn go_after(&mut self, other: Entity, speed: f32)
```

Walks after another object, as [`Travels::go_after`](travels.md#go_after) does.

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

Whether it is where it was sent.

**Returns** `bool`

### going

```rust
fn going(&self) -> Option<Going>
```

How it goes on. Nothing if it was not sent anywhere.

**Returns** [`Option<Going>`](going.md)
