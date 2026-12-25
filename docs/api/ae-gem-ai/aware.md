---
title: "Aware"
description: "Noticing others, for Me."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/aware.rs"
generated: true
---

# Aware

```rust
use ae_gem_ai::Aware;
```

Noticing others, for [`Me`](../ae-script/me.md). Most of it needs the part **Senses** on the object.

```rust
use ae_gem_ai::{Aware, Noticed};
use ae_gem_navigation::Travels;
use astra_engine::prelude::*;

script! {
    /// Hunts whoever it sees, and looks where it has heard something.
    struct Watchman {}
}

impl Script for Watchman {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me, _: &Noticed| {
            log::info!("{}: who is there?", me.name());
        });
    }

    fn fixed_update(&mut self, me: &mut Me) {
        if let Some(foe) = me.foe() {
            me.go_to(foe.place.local, 4.0);
        } else if let Some(noise) = me.suspicion() {
            me.go_to(noise.place.local, 1.5);
        }
    }
}
```

## What it needs

| Name | What it does |
|---|---|
| [`foe`](#foe) | The enemy that matters most: one it is sure of, better seen than remembered, and the nearest of them. |
| [`suspicion`](#suspicion) | What it has noticed without being sure, such as a noise or a shadow. |
| [`sees`](#sees) | Whether it sees somebody at this moment and knows who that is. |
| [`known`](#known) | What it knows about somebody. |
| [`all_known`](#all_known) | Everybody it knows something about. |
| [`danger`](#danger) | The nearest [`Danger`](danger.md) that it has noticed and has to get away from, until it is over. |
| [`be_dangerous`](#be_dangerous) | Makes everything up to some metres around it dangerous for some seconds, so that others run away. |
| [`notice`](#notice) | Notices somebody at once, such as whoever has hit it. |
| [`give_up`](#give_up) | Forgets somebody, such as when nobody is where they were seen last. |
| [`make_noise`](#make_noise) | Makes a noise at its place that others hear this far away, in metres. |
| [`anger_at`](#anger_at) | How angry it is with somebody, from 0 on. |
| [`provoke`](#provoke) | Makes it more angry with somebody, such as by the damage that they did, or less with a number below 0. |
| [`set_relation`](#set_relation) | Changes what two sides are to each other, by their names. |

### foe

```rust
fn foe(&self) -> Option<Known>
```

The enemy that matters most: one it is sure of, better seen than remembered, and the
nearest of them.

**Returns** [`Option<Known>`](known.md)

### suspicion

```rust
fn suspicion(&self) -> Option<Known>
```

What it has noticed without being sure, such as a noise or a shadow. The latest one.

**Returns** [`Option<Known>`](known.md)

### sees

```rust
fn sees(&self, who: Entity) -> bool
```

Whether it sees somebody at this moment and knows who that is.

**Parameters**

- `who`: `Entity`

**Returns** `bool`

### known

```rust
fn known(&self, who: Entity) -> Option<Known>
```

What it knows about somebody.

**Parameters**

- `who`: `Entity`

**Returns** [`Option<Known>`](known.md)

### all_known

```rust
fn all_known(&self) -> Vec<Known>
```

Everybody it knows something about.

**Returns** [`Vec<Known>`](known.md)

### danger

```rust
fn danger(&self) -> Option<Threat>
```

The nearest [`Danger`](danger.md) that it has noticed and has to get away from, until it is over.

**Returns** [`Option<Threat>`](threat.md)

### be_dangerous

```rust
fn be_dangerous(&mut self, reach: f32, seconds: f32)
```

Makes everything up to some metres around it dangerous for some seconds, so that others
run away.

**Parameters**

- `reach`: `f32`
- `seconds`: `f32`

### notice

```rust
fn notice(&mut self, who: Entity)
```

Notices somebody at once, such as whoever has hit it.

**Parameters**

- `who`: `Entity`

### give_up

```rust
fn give_up(&mut self, who: Entity)
```

Forgets somebody, such as when nobody is where they were seen last.

**Parameters**

- `who`: `Entity`

### make_noise

```rust
fn make_noise(&mut self, reach: f32)
```

Makes a noise at its place that others hear this far away, in metres. Behind walls it is
half as far.

**Parameters**

- `reach`: `f32`

### anger_at

```rust
fn anger_at(&self, who: Entity) -> f32
```

How angry it is with somebody, from 0 on.

**Parameters**

- `who`: `Entity`

**Returns** `f32`

### provoke

```rust
fn provoke(&mut self, by: Entity, much: f32)
```

Makes it more angry with somebody, such as by the damage that they did, or less with a
number below 0. It goes for those with whom it is angry even if others are nearer, and
even if there is [`Peace`](relation.md#peace) between their sides. Anger halves every 10 s.

**Parameters**

- `by`: `Entity`
- `much`: `f32`

### set_relation

```rust
fn set_relation(&mut self, one: &str, other: &str, relation: Relation)
```

Changes what two sides are to each other, by their names.

**Parameters**

- `one`: `&str`
- `other`: `&str`
- `relation`: [`Relation`](relation.md)
