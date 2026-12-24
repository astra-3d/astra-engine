---
title: "Curve"
description: "How much of a shape is seen in the course of a movement."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/face.rs"
generated: true
---

# Curve

```rust
use ae_gem_animation::Curve;
```

How much of a shape is seen in the course of a movement.

## Functions

### new

```rust
fn new(values: &[f32]) -> Self
```

A curve through values at even distances, with as few keys as it needs.

**Parameters**

- `values`: `&[f32]`

**Returns** `Self`

### at

```rust
fn at(&self, part: f32) -> f32
```

The value at a part of the movement, from 0 to 1.

**Parameters**

- `part`: `f32`

**Returns** `f32`

### bytes

```rust
fn bytes(&self) -> usize
```

How many bytes it needs.

**Returns** `usize`

## Traits

`Clone`, `Debug`, `Default`, `PartialEq`
