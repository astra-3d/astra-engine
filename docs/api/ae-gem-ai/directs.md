---
title: "Directs"
description: "Leading a game, for Me."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/director.rs"
generated: true
---

# Directs

```rust
use ae_gem_ai::Directs;
```

Leading a game, for [`Me`](../ae-script/me.md).

## What it needs

| Name | What it does |
|---|---|
| [`add_stress`](#add_stress) | Adds to the [`Stress`](stress.md) of this object, such as 0.2 for a hit. |
| [`stress`](#stress) | How hard-pressed this object is, from 0 to 1. |
| [`room_for_more`](#room_for_more) | How many more enemies the [`Director`](director.md) on this object wants now. |
| [`phase`](#phase) | What the [`Director`](director.md) on this object does now. |
| [`hidden_place`](#hidden_place) | A place on the ground that no player sees, between two distances from them, up to 40 m, and from where one can walk to them. |

### add_stress

```rust
fn add_stress(&mut self, amount: f32)
```

Adds to the [`Stress`](stress.md) of this object, such as 0.2 for a hit.

**Parameters**

- `amount`: `f32`

### stress

```rust
fn stress(&self) -> f32
```

How hard-pressed this object is, from 0 to 1.

**Returns** `f32`

### room_for_more

```rust
fn room_for_more(&self) -> u32
```

How many more enemies the [`Director`](director.md) on this object wants now.

**Returns** `u32`

### phase

```rust
fn phase(&self) -> Option<Phase>
```

What the [`Director`](director.md) on this object does now.

**Returns** [`Option<Phase>`](phase.md)

### hidden_place

```rust
fn hidden_place(&mut self, near: f32, far: f32) -> Option<Position>
```

A place on the ground that no player sees, between two distances from them, up to 40 m, and
from where one can walk to them. By chance another one each time. Nothing if none was
found, such as in an open field, and as long as the ground is not known yet.

Not for every tick: looking 40 m far takes about four times as long as 20 m.

**Parameters**

- `near`: `f32`
- `far`: `f32`

**Returns** [`Option<Position>`](../ae-world/position.md)
