---
title: "Gardener"
description: "Paints plants into a Garden, and takes them away again."
kind: "struct"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/gardener.rs"
generated: true
---

# Gardener

```rust
use ae_gem_vegetation::Gardener;
```

Paints plants into a [`Garden`](garden.md), and takes them away again.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | For a garden, and the land that it is on if there is one. |
| [`garden`](#garden) | What it works on. |
| [`land`](#land) | The land that it knows. |
| [`paint`](#paint) | Adds plants in a circle until they are as dense as their kinds say, only where they like the ground. |
| [`put_one`](#put_one) | Puts one plant exactly there, whether it likes the ground or not. |
| [`erase`](#erase) | Takes away the plants of some kinds in a circle. |
| [`let_grow`](#let_grow) | Lets kinds that grow by themselves do that again in a circle. |
| [`change`](#change) | Turns all plants in a circle into some of these kinds. |
| [`take`](#take) | Takes the nearest plant in a circle into the hand. |
| [`put_back`](#put_back) | Puts a plant down again, which looks as before. |
| [`finish`](#finish) | Ends a stroke, which is one step to undo. |
| [`step`](#step) | Takes the last stroke back, or does it again. |

### new

```rust
fn new(garden: Garden, land: Option<Land>) -> Self
```

For a garden, and the land that it is on if there is one.

**Parameters**

- `garden`: [`Garden`](garden.md)
- `land`: [`Option<Land>`](../ae-gem-terrain/land.md)

**Returns** `Self`

### garden

```rust
fn garden(&self) -> &Garden
```

What it works on.

**Returns** [`&Garden`](garden.md)

### land

```rust
fn land(&self) -> Option<&Land>
```

The land that it knows.

**Returns** [`Option<&Land>`](../ae-gem-terrain/land.md)

### paint

```rust
fn paint(
    &mut self,
    at: Position,
    radius: f32,
    kinds: &[PlantKind],
    strength: f32,
    on: Onto<'_>,
) -> Result<()>
```

Adds plants in a circle until they are as dense as their kinds say, only where they like
the ground. `strength` is the part of the missing ones that comes at once.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `kinds`: [`&[PlantKind]`](plantkind.md)
- `strength`: `f32`
- `on`: [`Onto<'_>`](onto.md)

**Returns** `Result<()>`

### put_one

```rust
fn put_one(&mut self, at: Position, kind: &PlantKind, on: Onto<'_>) -> Result<()>
```

Puts one plant exactly there, whether it likes the ground or not.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `kind`: [`&PlantKind`](plantkind.md)
- `on`: [`Onto<'_>`](onto.md)

**Returns** `Result<()>`

### erase

```rust
fn erase(
    &mut self,
    at: Position,
    radius: f32,
    kinds: &[PlantKind],
    strength: f32,
) -> Result<()>
```

Takes away the plants of some kinds in a circle. `strength` is the part of them that goes.
Those that grow by themselves do not come back there until they may
[`grow`](gardener.md#let_grow) again.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `kinds`: [`&[PlantKind]`](plantkind.md)
- `strength`: `f32`

**Returns** `Result<()>`

### let_grow

```rust
fn let_grow(&mut self, at: Position, radius: f32, kinds: &[PlantKind]) -> Result<()>
```

Lets kinds that grow by themselves do that again in a circle.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `kinds`: [`&[PlantKind]`](plantkind.md)

**Returns** `Result<()>`

### change

```rust
fn change(&mut self, at: Position, radius: f32, kinds: &[PlantKind]) -> Result<()>
```

Turns all plants in a circle into some of these kinds.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`
- `kinds`: [`&[PlantKind]`](plantkind.md)

**Returns** `Result<()>`

### take

```rust
fn take(&mut self, at: Position, radius: f32) -> Result<Option<Taken>>
```

Takes the nearest plant in a circle into the hand.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `at`: [`Position`](../ae-world/position.md)
- `radius`: `f32`

**Returns** [`Result<Option<Taken>>`](taken.md)

### put_back

```rust
fn put_back(&mut self, taken: Taken, at: Position, on: Onto<'_>) -> Result<()>
```

Puts a plant down again, which looks as before.

#### Errors

If something cannot be read from the disk.

**Parameters**

- `taken`: [`Taken`](taken.md)
- `at`: [`Position`](../ae-world/position.md)
- `on`: [`Onto<'_>`](onto.md)

**Returns** `Result<()>`

### finish

```rust
fn finish(&mut self) -> bool
```

Ends a stroke, which is one step to undo. Returns whether something has changed.

**Returns** `bool`

### step

```rust
fn step(&mut self, is_back: bool) -> bool
```

Takes the last stroke back, or does it again. False if there is none.

**Parameters**

- `is_back`: `bool`

**Returns** `bool`

## Traits

`Debug`
