---
title: "TacticsOne"
description: "The same as Tactics, for One of a crowd."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/tactics.rs"
generated: true
---

# TacticsOne

```rust
use ae_gem_ai::TacticsOne;
```

The same as [`Tactics`](tactics.md), for [`One`](../ae-script/one.md) of a crowd.

## What it needs

| Name | What it does |
|---|---|
| [`mates`](#mates) | The others of its [`Squad`](squad.md). |
| [`may_attack`](#may_attack) | Whether it is its turn, as [`Tactics::may_attack`](tactics.md#may_attack). |
| [`take_cover`](#take_cover) | Goes behind something, as [`Tactics::take_cover`](tactics.md#take_cover). |
| [`fight_from_cover`](#fight_from_cover) | Shoots over low cover, as [`Tactics::fight_from_cover`](tactics.md#fight_from_cover). |
| [`dodge`](#dodge) | Runs away from danger, as [`Tactics::dodge`](tactics.md#dodge). |
| [`take_shot`](#take_shot) | Goes where it can shoot from, as [`Tactics::take_shot`](tactics.md#take_shot). |
| [`surround`](#surround) | Goes around somebody, as [`Tactics::surround`](tactics.md#surround). |
| [`follow`](#follow) | Walks in a formation, as [`Tactics::follow`](tactics.md#follow). |
| [`search`](#search) | Looks for somebody, as [`Tactics::search`](tactics.md#search). |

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

Whether it is its turn, as [`Tactics::may_attack`](tactics.md#may_attack).

**Parameters**

- `who`: `Entity`
- `most`: `u32`

**Returns** `bool`

### take_cover

```rust
fn take_cover(&mut self, from: Entity, speed: f32) -> Does
```

Goes behind something, as [`Tactics::take_cover`](tactics.md#take_cover).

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

Shoots over low cover, as [`Tactics::fight_from_cover`](tactics.md#fight_from_cover).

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

Runs away from danger, as [`Tactics::dodge`](tactics.md#dodge).

**Parameters**

- `speed`: `f32`

**Returns** [`Does`](does.md)

### take_shot

```rust
fn take_shot(&mut self, at: Entity, near: f32, far: f32, speed: f32) -> Does
```

Goes where it can shoot from, as [`Tactics::take_shot`](tactics.md#take_shot).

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

Goes around somebody, as [`Tactics::surround`](tactics.md#surround).

**Parameters**

- `who`: `Entity`
- `radius`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)

### follow

```rust
fn follow(&mut self, who: Entity, formation: Formation, gap: f32, speed: f32) -> Does
```

Walks in a formation, as [`Tactics::follow`](tactics.md#follow).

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

Looks for somebody, as [`Tactics::search`](tactics.md#search).

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `speed`: `f32`

**Returns** [`Does`](does.md)
