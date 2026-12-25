---
title: "Memory"
description: "What somebody with Senses knows about others."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/sense.rs"
generated: true
---

# Memory

```rust
use ae_gem_ai::Memory;
```

What somebody with [`Senses`](senses.md) knows about others.

## Functions

| Name | What it does |
|---|---|
| [`all`](#all) | Everybody it knows something about, in no order. |
| [`of`](#of) | What it knows about somebody. |
| [`anger`](#anger) | How angry it is with somebody, from 0 on. |
| [`provoke`](#provoke) | Makes it more angry with somebody, or less with a number below 0. |
| [`foe`](#foe) | The enemy that matters most: one it is sure of, better seen than remembered, and the nearest of them to a place. |
| [`suspicion`](#suspicion) | What it has noticed last without being sure, such as a noise. |
| [`forget`](#forget) | Forgets somebody, for example when nobody is where they were seen last. |
| [`learn`](#learn) | Learns something. |

### all

```rust
fn all(&self) -> &[Known]
```

Everybody it knows something about, in no order.

**Returns** [`&[Known]`](known.md)

### of

```rust
fn of(&self, who: Entity) -> Option<&Known>
```

What it knows about somebody.

**Parameters**

- `who`: `Entity`

**Returns** [`Option<&Known>`](known.md)

### anger

```rust
fn anger(&self, who: Entity) -> f32
```

How angry it is with somebody, from 0 on.

**Parameters**

- `who`: `Entity`

**Returns** `f32`

### provoke

```rust
fn provoke(&mut self, who: Entity, much: f32)
```

Makes it more angry with somebody, or less with a number below 0. Of its own, anger halves
every 10 seconds.

**Parameters**

- `who`: `Entity`
- `much`: `f32`

### foe

```rust
fn foe(&self, from: Position) -> Option<&Known>
```

The enemy that matters most: one it is sure of, better seen than remembered, and the
nearest of them to a place. With an anger of 1, somebody matters like one who is half as
far away, with 2 like one a third as far away, and so on.

**Parameters**

- `from`: [`Position`](../ae-world/position.md)

**Returns** [`Option<&Known>`](known.md)

### suspicion

```rust
fn suspicion(&self) -> Option<&Known>
```

What it has noticed last without being sure, such as a noise. Worth a look.

**Returns** [`Option<&Known>`](known.md)

### forget

```rust
fn forget(&mut self, who: Entity)
```

Forgets somebody, for example when nobody is where they were seen last.

**Parameters**

- `who`: `Entity`

### learn

```rust
fn learn(&mut self, new: Known)
```

Learns something. What it is sure of stays so.

**Parameters**

- `new`: [`Known`](known.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`
