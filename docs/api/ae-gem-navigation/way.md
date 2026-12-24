---
title: "Way"
description: "Where somebody with a Trip is on the way."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Way

```rust
use ae_gem_navigation::Way;
```

Where somebody with a [`Trip`](trip.md) is on the way. Only for reading.

## Functions

| Name | What it does |
|---|---|
| [`going`](#going) | How the trip goes on. |
| [`is_for`](#is_for) | Whether it already tells about this trip, and not about the one before. |
| [`has_arrived`](#has_arrived) | Whether it is there. |
| [`crossing`](#crossing) | The passage in which it is, and how it gets through. |
| [`left`](#left) | About how far it still has to walk, in metres. |

### going

```rust
fn going(&self) -> Going
```

How the trip goes on.

**Returns** [`Going`](going.md)

### is_for

```rust
fn is_for(&self, trip: &Trip) -> bool
```

Whether it already tells about this trip, and not about the one before.

**Parameters**

- `trip`: [`&Trip`](trip.md)

**Returns** `bool`

### has_arrived

```rust
fn has_arrived(&self) -> bool
```

Whether it is there.

**Returns** `bool`

### crossing

```rust
fn crossing(&self) -> Option<(How, Entity)>
```

The passage in which it is, and how it gets through. For animations, such as climbing. A
jump that nobody has marked has `Entity::PLACEHOLDER` for it.

**Returns** [`Option<(How, Entity)>`](how.md)

### left

```rust
fn left(&self) -> f32
```

About how far it still has to walk, in metres.

**Returns** `f32`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`
