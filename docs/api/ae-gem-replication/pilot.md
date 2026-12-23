---
title: "Pilot"
description: "On a client: what the player does, and where that leads."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/drive.rs"
generated: true
---

# Pilot

```rust
use ae_gem_replication::Pilot;
```

On a client: what the player does, and where that leads. Set [`input`](pilot.md#input) in
every frame.

## Fields

### input

`D::Input`

What the player does now. After each tick it becomes [`Drive::held`](drive.md#held) of itself, so
something pressed between two ticks is not lost and counts once.

## Functions

| Name | What it does |
|---|---|
| [`entity`](#entity) | The entity that this player moves. |
| [`body`](#body) | Where it really is, without what hides corrections. |
| [`lead`](#lead) | Ticks from the last state of the server to now. |
| [`last_correction`](#last_correction) | How far the last state of the server was from what was expected, in metres. |

### entity

```rust
fn entity(&self) -> Option<Entity>
```

The entity that this player moves.

**Returns** `Option<Entity>`

### body

```rust
fn body(&self) -> Body
```

Where it really is, without what hides corrections.

**Returns** [`Body`](body.md)

### lead

```rust
fn lead(&self) -> u32
```

Ticks from the last state of the server to now. So many are repeated for each.

**Returns** `u32`

### last_correction

```rust
fn last_correction(&self) -> f32
```

How far the last state of the server was from what was expected, in metres.

**Returns** `f32`

## Traits

`Component`, `Default`, `Resource`
