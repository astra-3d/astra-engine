---
title: "Collider"
description: "A form that others cannot pass."
kind: "component"
package: "ae-gem-physics"
source: "gems/physics/shared/src/body.rs"
generated: true
---

# Collider

```rust
use ae_gem_physics::Collider;
```

A form that others cannot pass. Without a [`Body`](body.md) it stays where it is.

An entity that gets it also gets `Transform`.

## Fields

### shape

[`Shape`](shape.md)

Its form.

### middle

`Vec3`

Where its middle is, seen from the entity.

### is_trigger

`bool`

Others pass through it, and it only notices them.

### friction

`f32`

How much it holds on to what slides over it: 0 for ice, 1 for rubber.

### bounce

`f32`

How high things jump back: 0 for sand, 1 to never lose speed.

### layers

[`Layers`](layers.md)

Whom it meets.

## Functions

### new

```rust
fn new(shape: Shape) -> Self
```

A solid one with ordinary friction.

**Parameters**

- `shape`: [`Shape`](shape.md)

**Returns** `Self`

### trigger

```rust
fn trigger(shape: Shape) -> Self
```

One that only notices who is in it.

**Parameters**

- `shape`: [`Shape`](shape.md)

**Returns** `Self`

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
