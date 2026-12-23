---
title: "Surf"
description: "The surf that a Sea sends to its shores."
kind: "struct"
package: "ae-gem-water"
source: "gems/water/shared/src/surf.rs"
generated: true
---

# Surf

```rust
use ae_gem_water::Surf;
```

The surf that a [`Sea`](sea.md) sends to its shores.

## Fields

### height

`f32`

How high waves are before they break, in metres. Single ones reach twice as much.

### number

`f32`

2π divided by the length of the waves of the open sea with the most energy.

### wind

`[f32; 2]`

The direction of the wind, 1 long. Shores that it blows to have more surf.

## Functions

### highest

```rust
fn highest(&self) -> f32
```

How high the water can be over its level because of surf, in metres.

**Returns** `f32`

### climbs

```rust
fn climbs(&self) -> f32
```

How high over the level of the sea the beach gets wet, in metres: as far as the higher
ones of the waves run up.

**Returns** `f32`

### lift

```rust
fn lift(&self, coast: &Coast, place: Position, moment: Moment, sea: f32) -> Lifted
```

What surf does to the water that is at rest at a place. `coast` is from
[`Bed::coast`](bed.md#coast), and `sea` how high the waves of the open sea lift the water there.

On the beach the height is that of the thin water that runs up there, or somewhere in
the ground if there is none.

**Parameters**

- `coast`: [`&Coast`](coast.md)
- `place`: [`Position`](../ae-world/position.md)
- `moment`: [`Moment`](moment.md)
- `sea`: `f32`

**Returns** [`Lifted`](lifted.md)

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
