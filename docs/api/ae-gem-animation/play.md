---
title: "Play"
description: "A movement that is played over whatever a character does, for Figure::play."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/figure.rs"
generated: true
---

# Play

```rust
use ae_gem_animation::Play;
```

A movement that is played over whatever a character does, for [`Figure::play`](figure.md#play).

## Fields

### motion

`usize`

The number of the movement.

### joint

`&'a str`

Only this joint and all below it, or everything if it is empty.

### speed

`f32`

2 is twice as fast, and less than 0 is backwards.

### fade

`f32`

How many seconds it takes to go over to it. The way back takes as long, but at least a
fifth of a second.

### is_once

`bool`

Ends by itself. Otherwise it goes on until [`Figure::stop`](figure.md#stop).

### travels

`bool`

How far the root goes is told by [`Figure::travel`](figure.md#travel), and the shape stays.

### mirrored

`bool`

Left and right change places.

### section

`[f32; 2]`

Which part of the movement is done, from 0 to 1: from where to where. One that is done
again and again repeats only that.

### aim

[`Option<Aim>`](aim.md)

Where the body has to be at some part of the movement. [`Figure::travel`](figure.md#travel) then says how
far it goes in each tick to be there in time.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
