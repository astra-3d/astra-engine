---
title: "Paths"
description: "What is known about the ground and the ways on it."
kind: "resource"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Paths

```rust
use ae_gem_navigation::Paths;
```

What is known about the ground and the ways on it.

## Functions

| Name | What it does |
|---|---|
| [`route`](#route) | The way that somebody is on, from their feet to where they go, as far as it is known. |
| [`around`](#around) | All places up to some metres away that somebody can walk to, the nearest first, about one for each half metre. |
| [`tiles`](#tiles) | How many tiles of ground it knows. |
| [`goals`](#goals) | How many places somebody is on the way to. |

### route

```rust
fn route(&self, world: &World, who: Entity) -> Option<Vec<Position>>
```

The way that somebody is on, from their feet to where they go, as far as it is known. For
tools: it follows each step, so it is not for thousands.

**Parameters**

- `world`: `&World`
- `who`: `Entity`

**Returns** [`Option<Vec<Position>>`](../ae-world/position.md)

### around

```rust
fn around(&self, world: &World, who: Entity, reach: f32) -> Option<Vec<Nearby>>
```

All places up to some metres away that somebody can walk to, the nearest first, about
one for each half metre. Passages do not count. Nothing for whoever has no character or
does not stand, and as long as the ground is not known yet, which takes some ticks.

**Parameters**

- `world`: `&World`
- `who`: `Entity`
- `reach`: `f32`

**Returns** [`Option<Vec<Nearby>>`](nearby.md)

### tiles

```rust
fn tiles(&self) -> usize
```

How many tiles of ground it knows. For tools.

**Returns** `usize`

### goals

```rust
fn goals(&self) -> usize
```

How many places somebody is on the way to. For tools.

**Returns** `usize`

## Traits

`Component`, `Default`, `Resource`
