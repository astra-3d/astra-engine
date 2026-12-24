---
title: "Director"
description: "Leads a game by how hard-pressed the players are, the ones with Stress."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/director.rs"
generated: true
---

# Director

```rust
use ae_gem_ai::Director;
```

Leads a game by how hard-pressed the players are, the ones with [`Stress`](stress.md).

It makes no enemies. A script asks how many may come, and makes them:

```rust
use ae_gem_ai::Directs;
use astra_engine::prelude::*;

script! {
    /// Sends as many monsters as the director wants, from where nobody looks.
    struct Lair {
        monster: Pattern = Pattern::NONE,
    }
}

impl Script for Lair {
    fn start(&mut self, me: &mut Me) {
        me.every(0.5, |lair: &mut Self, me| {
            if me.room_for_more() == 0 {
                return;
            }
            if let Some(place) = me.hidden_place(12.0, 30.0) {
                me.spawn_pattern(&lair.monster, place.local + Vec3::Y);
            }
        });
    }
}
```

## Fields

### most

`u32`

How many enemies there are at most at a time for players of usual skill. For good ones up
to twice as many.

### rise

`f32`

How long it takes until all of them may come, in seconds.

### rest

`f32`

How long nobody new comes after a peak, in seconds.

### enough

`f32`

How much stress is enough, from 0 to 1.

### adapts

`bool`

It learns how good the players are, and makes it harder or easier.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | One that counts everybody of a [`Side`](side.md) as an enemy of the players. |
| [`phase`](#phase) | What it does now. |
| [`skill`](#skill) | How good it thinks the players are: 1 as usual, from 0.5 to 2. |
| [`wanted`](#wanted) | How many enemies there should be now. |
| [`room`](#room) | How many more may come now. |

### new

```rust
fn new(side: &str) -> Self
```

One that counts everybody of a [`Side`](side.md) as an enemy of the players.

**Parameters**

- `side`: `&str`

**Returns** `Self`

### phase

```rust
fn phase(&self) -> Phase
```

What it does now.

**Returns** [`Phase`](phase.md)

### skill

```rust
fn skill(&self) -> f32
```

How good it thinks the players are: 1 as usual, from 0.5 to 2.

**Returns** `f32`

### wanted

```rust
fn wanted(&self) -> u32
```

How many enemies there should be now.

**Returns** `u32`

### room

```rust
fn room(&self) -> u32
```

How many more may come now.

**Returns** `u32`

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
