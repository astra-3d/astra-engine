---
title: "Cast"
description: "A ray that is about to be sent, from Casts::cast or Casts::cast_to."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/scene/cast.rs"
generated: true
---

# Cast

```rust
use ae_gem_physics::Cast;
```

A ray that is about to be sent, from [`Casts::cast`](casts.md#cast) or [`Casts::cast_to`](casts.md#cast_to). It passes through
whoever sends it, and through triggers.

```rust
use ae_gem_physics::Casts;
use astra_engine::prelude::*;

script! {
    /// Shoots through its friends.
    struct Archer {}
}

impl Script for Archer {
    fn fixed_update(&mut self, me: &mut Me) {
        let ahead = me.forward();
        let hit = me.cast(ahead, 40.0).thick(0.1).skip::<Archer>().shown().first();
        if let Some(hit) = hit {
            me.other(hit.entity).destroy();
        }
    }
}
```

## Functions

| Name | What it does |
|---|---|
| [`from`](#from) | Begins somewhere else than at the place of the object, such as at its eyes. |
| [`from_place`](#from_place) | The same for a [`Position`](../ae-world/position.md), which is exact also very far away. |
| [`thick`](#thick) | A ball of this radius flies instead of a thin ray. |
| [`through`](#through) | Passes through another object too, such as the target or a weapon. |
| [`skip`](#skip) | Passes through all objects with a kind of script, and through what is inside of them. |
| [`only`](#only) | Meets only objects with a kind of script, and passes through everything else, walls too. |
| [`walls`](#walls) | Meets only what stays: floors, walls, doors and lifts. |
| [`triggers`](#triggers) | Meets triggers too. |
| [`layers`](#layers) | Meets only colliders in these [`Layers`](layers.md). |
| [`shown`](#shown) | Draws the ray in the editor: green if its way is free, and red up to what it meets. |
| [`first`](#first) | The first thing that it meets. |
| [`all`](#all) | Everything on its way, the nearest first. |
| [`is_clear`](#is_clear) | Whether it meets nothing. |

### from

```rust
fn from(self, place: Vec3) -> Self
```

Begins somewhere else than at the place of the object, such as at its eyes.

**Parameters**

- `place`: `Vec3`

**Returns** `Self`

### from_place

```rust
fn from_place(self, place: Position) -> Self
```

The same for a [`Position`](../ae-world/position.md), which is exact also very far away.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)

**Returns** `Self`

### thick

```rust
fn thick(self, radius: f32) -> Self
```

A ball of this radius flies instead of a thin ray. It finds what a ray would miss
narrowly, and does not fit through small gaps.

**Parameters**

- `radius`: `f32`

**Returns** `Self`

### through

```rust
fn through(self, other: Entity) -> Self
```

Passes through another object too, such as the target or a weapon.

**Parameters**

- `other`: `Entity`

**Returns** `Self`

### skip

```rust
fn skip<S: Script>(self) -> Self
```

Passes through all objects with a kind of script, and through what is inside of them.

**Returns** `Self`

### only

```rust
fn only<S: Script>(self) -> Self
```

Meets only objects with a kind of script, and passes through everything else, walls too.
Said more than once, it meets each of these kinds.

**Returns** `Self`

### walls

```rust
fn walls(self) -> Self
```

Meets only what stays: floors, walls, doors and lifts.

**Returns** `Self`

### triggers

```rust
fn triggers(self) -> Self
```

Meets triggers too.

**Returns** `Self`

### layers

```rust
fn layers(self, layers: u32) -> Self
```

Meets only colliders in these [`Layers`](layers.md).

**Parameters**

- `layers`: `u32`

**Returns** `Self`

### shown

```rust
fn shown(self) -> Self
```

Draws the ray in the editor: green if its way is free, and red up to what it meets.

**Returns** `Self`

### first

```rust
fn first(&self) -> Option<Hit>
```

The first thing that it meets.

**Returns** [`Option<Hit>`](hit.md)

### all

```rust
fn all(&self) -> Vec<Hit>
```

Everything on its way, the nearest first. Each object with a collider is there once.

**Returns** [`Vec<Hit>`](hit.md)

### is_clear

```rust
fn is_clear(&self) -> bool
```

Whether it meets nothing.

**Returns** `bool`
