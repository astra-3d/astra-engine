---
title: "Moves"
description: "How something is turned and moved, from key to key."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/clip.rs"
generated: true
---

# Moves

```rust
use ae_gem_animation::Moves;
```

How something is turned and moved, from key to key.

## Fields

### turns

[`Vec<Key<Quat>>`](key.md)

How far it is turned from where it would be, as quaternions.

### places

[`Vec<Key<Vec3>>`](key.md)

How far it is moved from where it would be, in metres, seen from the model.

## Functions

### is_empty

```rust
fn is_empty(&self) -> bool
```

Whether it has no key.

**Returns** `bool`

### at

```rust
fn at(&self, time: f32, round: Option<f32>) -> (Quat, Vec3)
```

The turn and the place at a time.

**Parameters**

- `time`: `f32`
- `round`: `Option<f32>`

**Returns** `(Quat, Vec3)`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
