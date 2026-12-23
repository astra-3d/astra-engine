---
title: "Transform"
description: "Where an entity is in its Sector, how it is turned and how large it is."
kind: "component"
package: "ae-world"
source: "crates/ae-world/src/lib.rs"
generated: true
---

# Transform

```rust
use astra_engine::prelude::*;
```

Where an entity is in its [`Sector`](sector.md), how it is turned and how large it is.

An entity that gets it also gets `Sector`.

## Fields

### translation

`Vec3`

The place, in metres from the middle of the sector.

### rotation

`Quat`

The rotation.

### scale

`Vec3`

The scale along the entity's own axes.

## Constants

### IDENTITY

```rust
const IDENTITY: Self = _;
```

At the origin, not turned, at its own size.

## Functions

### at

```rust
const fn at(translation: Vec3) -> Self
```

At a place, not turned, at its own size.

**Parameters**

- `translation`: `Vec3`

**Returns** `Self`

### looking_at

```rust
fn looking_at(self, target: Vec3) -> Self
```

The same place, facing `target` with its head up. Looking straight up or down
leaves the direction of the head to chance.

**Parameters**

- `target`: `Vec3`

**Returns** `Self`

### matrix

```rust
fn matrix(&self) -> Affine3A
```

The transform as a matrix.

**Returns** `Affine3A`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
