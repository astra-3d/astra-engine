---
title: "Bodies"
description: "All lakes and rivers of a world, in a grid."
kind: "resource"
package: "ae-gem-water"
source: "gems/water/shared/src/bodies.rs"
generated: true
---

# Bodies

```rust
use ae_gem_water::Bodies;
```

All lakes and rivers of a world, in a grid.

[`WaterGem`](watergem.md) keeps it in step with entities that have a [`Lake`](lake.md) or a
[`River`](river.md). Without entities, use [`insert`](bodies.md#insert) and [`remove`](bodies.md#remove), with
any entity as the name.

Two lakes should not overlap, but if they do, the higher one counts.

## Functions

| Name | What it does |
|---|---|
| [`insert`](#insert) | Adds a lake or a river under a name, and replaces what had that name. |
| [`remove`](#remove) | Forgets a lake or a river. |
| [`get`](#get) | The lake or river with this name. |
| [`iter`](#iter) | All lakes and rivers, with their names. |

### insert

```rust
fn insert(&mut self, name: Entity, body: impl Into<Body>)
```

Adds a lake or a river under a name, and replaces what had that name.

**Parameters**

- `name`: `Entity`
- `body`: [`impl Into<Body>`](body.md)

### remove

```rust
fn remove(&mut self, name: Entity) -> bool
```

Forgets a lake or a river. Returns whether it was there.

**Parameters**

- `name`: `Entity`

**Returns** `bool`

### get

```rust
fn get(&self, name: Entity) -> Option<&Body>
```

The lake or river with this name.

**Parameters**

- `name`: `Entity`

**Returns** [`Option<&Body>`](body.md)

### iter

```rust
fn iter(&self) -> impl Iterator<Item = (Entity, &Body)>
```

All lakes and rivers, with their names.

**Returns** [`impl Iterator<Item = (Entity, &Body)>`](body.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
