---
title: "Smooth"
description: "Draws an entity between its places in the last two ticks, so that what moves 20 times a second looks smooth at any frame rate."
kind: "component"
package: "ae-look"
source: "crates/ae-look/src/smooth.rs"
generated: true
---

# Smooth

```rust
use astra_engine::prelude::*;
```

Draws an entity between its places in the last two ticks, so that what moves 20 times a
second looks smooth at any frame rate. It is shown up to one tick late.

For entities that rules move in ticks. What is moved or turned in frames is shown as it is, each
for itself: a camera that walks in ticks and looks around in frames does both smoothly.

Insert a new one to make the entity jump, for example when it is teleported.

## Functions

| Name | What it does |
|---|---|
| [`seen`](#seen) | Where the entity is seen. |
| [`tick`](#tick) | Remembers where the entity is after a tick. |
| [`frame`](#frame) | Remembers where it is in a frame, after everything has moved, like [`tick`](smooth.md#tick). |
| [`has_news`](#has_news) | Whether it has to be shown in another place than in the last frame. |

### seen

```rust
fn seen(&self, now: (Sector, Transform), fraction: f32) -> (Sector, Transform)
```

Where the entity is seen. `now` is its place, and `fraction` is how much of the time
to the next tick has passed.

**Parameters**

- `now`: [`(Sector, Transform)`](../ae-world/sector.md)
- `fraction`: `f32`

**Returns** [`(Sector, Transform)`](../ae-world/sector.md)

### tick

```rust
fn tick(&mut self, now: (Sector, Transform))
```

Remembers where the entity is after a tick. The renderer does this by itself.

**Parameters**

- `now`: [`(Sector, Transform)`](../ae-world/sector.md)

### frame

```rust
fn frame(&mut self, now: (Sector, Transform))
```

Remembers where it is in a frame, after everything has moved, like
[`tick`](smooth.md#tick).

**Parameters**

- `now`: [`(Sector, Transform)`](../ae-world/sector.md)

### has_news

```rust
fn has_news(&mut self) -> bool
```

Whether it has to be shown in another place than in the last frame. Once it rests, this is
false until the next tick that moves it.

**Returns** `bool`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`
