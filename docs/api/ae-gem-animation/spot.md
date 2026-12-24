---
title: "Spot"
description: "A place, a turn and a size, seen from the joint above."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motions.rs"
generated: true
---

# Spot

```rust
use ae_gem_animation::Spot;
```

A place, a turn and a size, seen from the joint above.

## Fields

### rotation

`Quat`

How it is turned.

### translation

`Vec3`

Where it is, in metres.

### scale

`f32`

How large it is, the same in all directions.

## Constants

### IDENTITY

```rust
const IDENTITY: Self = _;
```

At the middle of the joint above.

## Functions

### mix

```rust
fn mix(self, to: Self, part: f32) -> Self
```

Part of the way to another one, from 0 to 1.

**Parameters**

- `to`: `Self`
- `part`: `f32`

**Returns** `Self`

### around

```rust
fn around(self, inner: Self) -> Self
```

What is at `inner` in here, seen from outside.

**Parameters**

- `inner`: `Self`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
