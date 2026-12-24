---
title: "Tactics"
description: "Working together and choosing good places, for Me."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/tactics.rs"
generated: true
---

# Tactics

```rust
use ae_gem_ai::Tactics;
```

Working together and choosing good places, for [`Me`](../ae-script/me.md). Say these in every tick as long as they
should go on. Most of them answer with [`Does`](does.md), so that they fit into a
plan.

```rust
use ae_gem_ai::{Aware, Does, Tactics};
use astra_engine::prelude::*;

script! {
    /// Shoots when it is its turn, and hides as long as others do.
    struct Soldier {
        reload: f32,
    }
}

impl Script for Soldier {
    fn fixed_update(&mut self, me: &mut Me) {
        let Some(foe) = me.foe() else { return };
        self.reload -= me.delta();
        if !me.may_attack(foe.who, 2) {
            me.take_cover(foe.who, 4.5);
        } else if me.take_shot(foe.who, 4.0, 15.0, 4.0) == Does::Done && self.reload <= 0.0 {
            self.reload = 0.5;
            log::info!("{} shoots", me.name());
        }
    }
}
```

## What it needs

| Name | What it does |
|---|---|
| [`mates`](#mates) | The others of its [`Squad`](squad.md). |
| [`may_attack`](#may_attack) | Whether it is its turn to attack somebody, so that not all of a squad do so at once. |
| [`take_cover`](#take_cover) | Goes behind something that hides it from somebody, and crouches there if it is low. |
| [`fight_from_cover`](#fight_from_cover) | Goes behind something low, between two distances from somebody, where it is hidden as long as it crouches, and can shoot when it stands. |
| [`dodge`](#dodge) | Runs away from the [`danger`](aware.md#danger) that it has noticed: behind something, or as far as it takes. |
| [`take_shot`](#take_shot) | Goes to the nearest place between two distances from which nothing is between it and somebody. |
| [`surround`](#surround) | Goes around somebody together with all of its squad who do the same, with the same room between them. |
| [`follow`](#follow) | Walks with somebody in a formation, with some metres between two. |
| [`search`](#search) | Looks for somebody around a place: there first, and then behind the things around it, each of a squad somewhere else. |

### mates

```rust
fn mates(&self) -> Vec<Entity>
```

The others of its [`Squad`](squad.md).

**Returns** `Vec<Entity>`

### may_attack

```rust
fn may_attack(&mut self, who: Entity, most: u32) -> bool
```

Whether it is its turn to attack somebody, so that not all of a squad do so at once. At
most so many may. After 3 s others get their turn. Without a squad it always may.

**Parameters**

- `who`: `Entity`
- `most`: `u32`

**Returns** `bool`

### take_cover

```rust
fn take_cover(&mut self, from: Entity, speed: f32) -> Does
```

Goes behind something that hides it from somebody, and crouches there if it is low. Done as
long as it is there, and failed if there is nothing within 14 m.

**Parameters**

- `from`: `Entity`
- `speed`: `f32`

**Returns** [`Does`](does.md)

### fight_from_cover

```rust
fn fight_from_cover(
    &mut self,
    who: Entity,
    near: f32,
    far: f32,
    speed: f32,
    rises: bool,
) -> Does
```

Goes behind something low, between two distances from somebody, where it is hidden as long
as it crouches, and can shoot when it stands. It crouches there, and stands up as long as
`rises` is true. Done as long as it is there, and failed if there is no such place.

**Parameters**

- `who`: `Entity`
- `near`: `f32`
- `far`: `f32`
- `speed`: `f32`
- `rises`: `bool`

**Returns** [`Does`](does.md)

### dodge

```rust
fn dodge(&mut self, speed: f32) -> Does
```

Runs away from the [`danger`](aware.md#danger) that it has noticed: behind something,
or as far as it takes. Done as soon as it is safe.

**Parameters**

- `speed`: `f32`

**Returns** [`Does`](does.md)

### take_shot

```rust
fn take_shot(&mut self, at: Entity, near: f32, far: f32, speed: f32) -> Does
```

Goes to the nearest place between two distances from which nothing is between it and
somebody. Done as long as it is there.

**Parameters**

- `at`: `Entity`
- `near`: `f32`
- `far`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)

### surround

```rust
fn surround(&mut self, who: Entity, radius: f32, speed: f32) -> Does
```

Goes around somebody together with all of its squad who do the same, with the same room
between them. Done as long as it is at its place.

**Parameters**

- `who`: `Entity`
- `radius`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)

### follow

```rust
fn follow(&mut self, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does
```

Walks with somebody in a formation, with some metres between two. Everybody who follows
the same one gets a place of their own. Done as long as it is there.

**Parameters**

- `who`: `Entity`
- `formation`: [`Formation`](formation.md)
- `gap`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)

### search

```rust
fn search(&mut self, place: Position, radius: f32, speed: f32) -> Does
```

Looks for somebody around a place: there first, and then behind the things around it, each
of a squad somewhere else. Done once it has looked at six places.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)
