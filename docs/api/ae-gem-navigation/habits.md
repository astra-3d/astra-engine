---
title: "Habits"
description: "What characters do on and on, for Me."
kind: "trait"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/habit.rs"
generated: true
---

# Habits

```rust
use ae_gem_navigation::Habits;
```

What characters do on and on, for [`Me`](../ae-script/me.md). Say it in every
`fixed_update`, as long as it should go on.

```rust
use ae_gem_navigation::Habits;
use astra_engine::prelude::*;

script! {
    /// Runs from the player, and strolls about when nobody is there.
    pub struct Deer {
        home: Vec3,
    }
}

impl Script for Deer {
    fn start(&mut self, me: &mut Me) {
        self.home = me.position();
    }

    fn fixed_update(&mut self, me: &mut Me) {
        let is_safe = me.find("Player").is_none_or(|player| me.flee(player, 15.0, 6.0));
        if is_safe {
            me.wander(self.home, 20.0, 1.2);
        }
    }
}
```

## What it needs

| Name | What it does |
|---|---|
| [`patrol`](#patrol) | Walks from one place to the next and begins again, with some seconds at each. |
| [`wander`](#wander) | Strolls about in a circle around a place, with short rests. |
| [`flee`](#flee) | Runs away from somebody until it is this far away. |
| [`keep_distance`](#keep_distance) | Stays between two distances from somebody, such as to shoot. |
| [`nearby`](#nearby) | All places up to some metres away that it can walk to. |

### patrol

```rust
fn patrol(&mut self, places: &[Vec3], speed: f32, rest: f32)
```

Walks from one place to the next and begins again, with some seconds at each. It begins at
the nearest one. After something else, it goes on where it was.

**Parameters**

- `places`: `&[Vec3]`
- `speed`: `f32`
- `rest`: `f32`

### wander

```rust
fn wander(&mut self, middle: Vec3, radius: f32, speed: f32)
```

Strolls about in a circle around a place, with short rests.

**Parameters**

- `middle`: `Vec3`
- `radius`: `f32`
- `speed`: `f32`

### flee

```rust
fn flee(&mut self, from: Entity, far: f32, speed: f32) -> bool
```

Runs away from somebody until it is this far away. True if it is. It does not run into
corners from which it cannot get out, as far as it can see them.

**Parameters**

- `from`: `Entity`
- `far`: `f32`
- `speed`: `f32`

**Returns** `bool`

### keep_distance

```rust
fn keep_distance(&mut self, other: Entity, near: f32, far: f32, speed: f32) -> bool
```

Stays between two distances from somebody, such as to shoot. True if it is there.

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

All places up to some metres away that it can walk to. See [`Paths::around`](paths.md#around).

**Parameters**

- `reach`: `f32`

**Returns** [`Option<Vec<Nearby>>`](nearby.md)
