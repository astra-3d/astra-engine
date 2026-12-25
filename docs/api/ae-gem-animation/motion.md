---
title: "Motion"
description: "A movement, such as a walk."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motion.rs"
generated: true
---

# Motion

```rust
use ae_gem_animation::Motion;
```

A movement, such as a walk.

## Fields

### name

`String`

Its name in the file.

### from

`String`

The file it was lent from, without folder and ending. Empty for the model's own.

### length

`f32`

How long it takes, in seconds.

### ground_speed

`f32`

How fast the ground goes by under the feet, in metres per second. 0 for one that stays
where it is.

### root

`Option<usize>`

The joint that carries the whole body away, if one does: that of a roll goes ahead with
it, and that of a walk on the spot does not.

### turns

[`Curve`](curve.md)

How far the body has turned to its left when so much of the movement is done, in radians.
Always 0 if it looks to the same side at the end.

### shapes

[`Vec<(usize, Curve)>`](curve.md)

How much of some of [`Motions::shapes`](motions.md#shapes) is seen, by their number.

## Functions

| Name | What it does |
|---|---|
| [`full_name`](#full_name) | A name that finds this one, even if the model has its own one with the same name: `Walk`, or `mannequin:Walk` for one that was lent. |
| [`steps`](#steps) | How many samples there are, without the one at the end. |
| [`tracks`](#tracks) | How each joint moves. |
| [`samples`](#samples) | The samples, [`stride`](motion.md#stride) in each step. |
| [`stride`](#stride) | How many samples belong to one step. |
| [`bytes`](#bytes) | How many bytes it needs. |
| [`spot`](#spot) | The spot of one joint at a part of the movement, from 0 to 1, seen from the joint above. |

### full_name

```rust
fn full_name(&self) -> String
```

A name that finds this one, even if the model has its own one with the same name:
`Walk`, or `mannequin:Walk` for one that was lent.

**Returns** `String`

### steps

```rust
fn steps(&self) -> usize
```

How many samples there are, without the one at the end. At least 1.

**Returns** `usize`

### tracks

```rust
fn tracks(&self) -> &[Track]
```

How each joint moves.

**Returns** [`&[Track]`](track.md)

### samples

```rust
fn samples(&self) -> &[[i16; 4]]
```

The samples, [`stride`](motion.md#stride) in each step. A turn is a quaternion, and a place
with its size is a part of [`Track::wide`](track.md#wide) and [`Track::grows`](track.md#grows) on each side of
[`Track::still`](track.md#still). All go from -1 to 1.

**Returns** `&[[i16; 4]]`

### stride

```rust
fn stride(&self) -> usize
```

How many samples belong to one step.

**Returns** `usize`

### bytes

```rust
fn bytes(&self) -> usize
```

How many bytes it needs.

**Returns** `usize`

### spot

```rust
fn spot(&self, joint: usize, part: f32) -> Option<Spot>
```

The spot of one joint at a part of the movement, from 0 to 1, seen from the joint above.

**Parameters**

- `joint`: `usize`
- `part`: `f32`

**Returns** [`Option<Spot>`](spot.md)

## Traits

`Clone`, `Debug`, `PartialEq`
