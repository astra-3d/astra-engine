---
title: "Build"
description: "The parts of a body that is built like that of a person."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/build.rs"
generated: true
---

# Build

```rust
use ae_gem_animation::Build;
```

The parts of a body that is built like that of a person. What a skeleton does not have is
missing, so an animal has only some of them.

Names decide, as those programs write them that most models come from: Blender, Mixamo,
Unreal, Unity and VRM.

## Fields

### hips

`Option<usize>`

The joint that carries the body.

### spine

`Vec<usize>`

From the one above the hips up to the chest.

### neck

`Option<usize>`

The neck, if it has one.

### head

`Option<usize>`

The head.

### shoulders

`[Option<usize>; 2]`

The left and the right shoulder, which are above the arms.

### arms

[`[Option<Limb>; 2]`](limb.md)

The left and the right arm.

### legs

[`[Option<Limb>; 2]`](limb.md)

The left and the right leg.

### toes

`[Option<usize>; 2]`

The left and the right joint of the toes.

### fingers

`[[Vec<usize>; 5]; 2]`

The joints of the fingers of the left and the right hand, from the hand outwards: thumb,
index, middle, ring and little finger. Empty for those that are missing.

## Functions

### of

```rust
fn of(motions: &Motions) -> Self
```

Finds the parts of a skeleton.

**Parameters**

- `motions`: [`&Motions`](motions.md)

**Returns** `Self`

### has_legs

```rust
fn has_legs(&self) -> bool
```

Whether it can stand on two legs.

**Returns** `bool`

### is_person

```rust
fn is_person(&self) -> bool
```

Whether everything is there that a falling body needs.

**Returns** `bool`

## Traits

`Clone`, `Debug`, `Default`, `Eq`, `PartialEq`
