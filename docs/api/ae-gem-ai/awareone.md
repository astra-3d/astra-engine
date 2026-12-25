---
title: "AwareOne"
description: "The same for One of a crowd."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/aware.rs"
generated: true
---

# AwareOne

```rust
use ae_gem_ai::AwareOne;
```

The same for [`One`](../ae-script/one.md) of a crowd.

## What it needs

| Name | What it does |
|---|---|
| [`foe`](#foe) | The enemy that matters most, as [`Aware::foe`](aware.md#foe). |
| [`suspicion`](#suspicion) | What it has noticed without being sure, as [`Aware::suspicion`](aware.md#suspicion). |
| [`sees`](#sees) | Whether it sees somebody at this moment and knows who that is. |
| [`known`](#known) | What it knows about somebody. |
| [`danger`](#danger) | The nearest [`Danger`](danger.md) that it has to get away from, as [`Aware::danger`](aware.md#danger). |
| [`be_dangerous`](#be_dangerous) | Makes everything around it dangerous, after all of the crowd have run. |
| [`notice`](#notice) | Notices somebody, after all of the crowd have run. |
| [`give_up`](#give_up) | Forgets somebody, after all of the crowd have run. |
| [`make_noise`](#make_noise) | Makes a noise, after all of the crowd have run. |
| [`anger_at`](#anger_at) | How angry it is with somebody, from 0 on. |
| [`provoke`](#provoke) | Makes it more angry with somebody, as [`Aware::provoke`](aware.md#provoke), after all of the crowd have run. |
| [`set_relation`](#set_relation) | Changes what two sides are to each other, after all of the crowd have run. |

### foe

```rust
fn foe(&self) -> Option<Known>
```

The enemy that matters most, as [`Aware::foe`](aware.md#foe).

**Returns** [`Option<Known>`](known.md)

### suspicion

```rust
fn suspicion(&self) -> Option<Known>
```

What it has noticed without being sure, as [`Aware::suspicion`](aware.md#suspicion).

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

### danger

```rust
fn danger(&self) -> Option<Threat>
```

The nearest [`Danger`](danger.md) that it has to get away from, as [`Aware::danger`](aware.md#danger).

**Returns** [`Option<Threat>`](threat.md)

### be_dangerous

```rust
fn be_dangerous(&mut self, reach: f32, seconds: f32)
```

Makes everything around it dangerous, after all of the crowd have run.

**Parameters**

- `reach`: `f32`
- `seconds`: `f32`

### notice

```rust
fn notice(&mut self, who: Entity)
```

Notices somebody, after all of the crowd have run.

**Parameters**

- `who`: `Entity`

### give_up

```rust
fn give_up(&mut self, who: Entity)
```

Forgets somebody, after all of the crowd have run.

**Parameters**

- `who`: `Entity`

### make_noise

```rust
fn make_noise(&mut self, reach: f32)
```

Makes a noise, after all of the crowd have run.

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

Makes it more angry with somebody, as [`Aware::provoke`](aware.md#provoke), after all of the crowd have run.

**Parameters**

- `by`: `Entity`
- `much`: `f32`

### set_relation

```rust
fn set_relation(&mut self, one: &str, other: &str, relation: Relation)
```

Changes what two sides are to each other, after all of the crowd have run.

**Parameters**

- `one`: `&str`
- `other`: `&str`
- `relation`: [`Relation`](relation.md)
