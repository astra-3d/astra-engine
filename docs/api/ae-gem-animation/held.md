---
title: "Held"
description: "On an entity that is held by a joint of a character, such as a sword in a hand."
kind: "component"
package: "ae-gem-animation"
source: "gems/animation/shared/src/touch.rs"
generated: true
---

# Held

```rust
use ae_gem_animation::Held;
```

On an entity that is held by a joint of a character, such as a sword in a hand. It goes
where the joint goes, and keeps its own size.

An entity that gets it also gets `Transform`.

## Fields

### by

`Entity`

The character.

### joint

`usize`

The number of the joint.

### place

`Vec3`

Where it is, seen from the joint, in metres of the model.

### turn

`Quat`

How it is turned, seen from the joint.

## Functions

### new

```rust
fn new(
    by: Entity,
    motions: &Motions,
    joint: &str,
    place: Option<Vec3>,
    turn: Quat,
) -> Option<Self>
```

By a joint, at a place and turned as seen from the model while the model stands as in its
file. None if there is no such joint, see [`Motions::joint`](motions.md#joint).

**Parameters**

- `by`: `Entity`
- `motions`: [`&Motions`](motions.md)
- `joint`: `&str`
- `place`: `Option<Vec3>`
- `turn`: `Quat`

**Returns** `Option<Self>`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
