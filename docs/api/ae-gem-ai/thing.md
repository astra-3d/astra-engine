---
title: "Thing"
description: "What a value of a behaviour is at a moment."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Thing

```rust
use ae_gem_ai::Thing;
```

What a value of a behaviour is at a moment.

## Variants

### Nothing

There is none.

### Number

A number, or on and off, which are 1 and 0.

- `f32`

### Place

A place in the world.

- [`Position`](../ae-world/position.md)

### Object

Another object.

- `Entity`

## Functions

### is_on

```rust
fn is_on(self) -> bool
```

Whether it is something, and not 0.

**Returns** `bool`

### number

```rust
fn number(self) -> f32
```

The number that it is. An object or a place counts as 1.

**Returns** `f32`

### object

```rust
fn object(self) -> Option<Entity>
```

The object that it is.

**Returns** `Option<Entity>`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `From`, `PartialEq`
