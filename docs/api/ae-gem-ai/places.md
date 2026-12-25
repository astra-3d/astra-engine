---
title: "Places"
description: "What a good place is like."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/places.rs"
generated: true
---

# Places

```rust
use ae_gem_ai::Places;
```

What a good place is like. First come wishes that a place must meet, then those that make one
better than another.

```rust
use ae_gem_ai::{Asks, Places};
use ae_gem_navigation::Travels;
use astra_engine::prelude::*;

script! {
    /// Waits where the player does not see it, but not far away.
    struct Ghost {}
}

impl Script for Ghost {
    fn start(&mut self, me: &mut Me) {
        me.every(2.0, |_: &mut Self, me| {
            let Some(player) = me.find("Player") else { return };
            let at = me.other(player).place();
            let wanted = Places::up_to(20.0).hidden_from(at).between(at, 5.0, 25.0).near(at, 1.0);
            if let Some(place) = me.best_place(&wanted) {
                me.go_to(place.local, 3.0);
            }
        });
    }
}
```

## Functions

| Name | What it does |
|---|---|
| [`up_to`](#up_to) | All places up to some metres away, on the way that one has to walk. |
| [`between`](#between) | Only places between two distances from there, in metres. |
| [`sees`](#sees) | Only places from which one can see something there. |
| [`hidden_from`](#hidden_from) | Only places that nobody sees whose eyes are there. |
| [`with_room`](#with_room) | Only places with this much room to all others of its squad and where they go, in metres. |
| [`near`](#near) | The nearer to there, the better. |
| [`far_from`](#far_from) | The further away from there, the better. |
| [`by_chance`](#by_chance) | Takes one that is not always the best: up to this many metres worse. |

### up_to

```rust
fn up_to(reach: f32) -> Self
```

All places up to some metres away, on the way that one has to walk. At most 40.

**Parameters**

- `reach`: `f32`

**Returns** `Self`

### between

```rust
fn between(self, from: Position, near: f32, far: f32) -> Self
```

Only places between two distances from there, in metres.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `near`: `f32`
- `far`: `f32`

**Returns** `Self`

### sees

```rust
fn sees(self, what: Position) -> Self
```

Only places from which one can see something there.

**Parameters**

- `what`: [`Position`](../ae-world/position.md)

**Returns** `Self`

### hidden_from

```rust
fn hidden_from(self, eyes: Position) -> Self
```

Only places that nobody sees whose eyes are there.

**Parameters**

- `eyes`: [`Position`](../ae-world/position.md)

**Returns** `Self`

### with_room

```rust
fn with_room(self, room: f32) -> Self
```

Only places with this much room to all others of its squad and where they go, in metres.

**Parameters**

- `room`: `f32`

**Returns** `Self`

### near

```rust
fn near(self, to: Position, weight: f32) -> Self
```

The nearer to there, the better. A `weight` of 1 counts as much as the way that it has to
walk itself.

**Parameters**

- `to`: [`Position`](../ae-world/position.md)
- `weight`: `f32`

**Returns** `Self`

### far_from

```rust
fn far_from(self, from: Position, weight: f32) -> Self
```

The further away from there, the better.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)
- `weight`: `f32`

**Returns** `Self`

### by_chance

```rust
fn by_chance(self, metres: f32) -> Self
```

Takes one that is not always the best: up to this many metres worse.

**Parameters**

- `metres`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Debug`, `PartialEq`
