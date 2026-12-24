---
title: "Motion"
description: "A movement, such as a walk."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motions.rs"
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

### length

`f32`

How long it takes, in seconds.

### spots

[`Vec<Spot>`](spot.md)

The spots of all joints for each sample, at even distances from the beginning to the end,
and both of these are among them.

### ground_speed

`f32`

How fast the ground goes by under the feet, in metres per second. 0 for one that stays
where it is.

### root

`Option<usize>`

The joint that carries the whole body away, if one does: that of a roll goes ahead with
it, and that of a walk on the spot does not.

## Functions

### steps

```rust
fn steps(&self, joints: usize) -> usize
```

How many samples there are, without the one at the end. At least 1.

**Parameters**

- `joints`: `usize`

**Returns** `usize`

## Traits

`Clone`, `Debug`, `PartialEq`
