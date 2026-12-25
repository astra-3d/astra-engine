---
title: "Trip"
description: "Sends a Character or a Flyer somewhere."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Trip

```rust
use ae_gem_navigation::Trip;
```

Sends a [`Character`](../ae-gem-physics/character.md) or a [`Flyer`](flyer.md) somewhere. Without it, that is no longer led.

An entity that gets it also gets `Way`.

## Fields

### to

[`Destination`](destination.md)

Where to.

### speed

`f32`

How fast, in m/s.

### near

`f32`

It has arrived this near to it, in metres.

## Functions

### to

```rust
fn to(place: Position, speed: f32) -> Self
```

To a place.

**Parameters**

- `place`: [`Position`](../ae-world/position.md)
- `speed`: `f32`

**Returns** `Self`

### after

```rust
fn after(entity: Entity, speed: f32) -> Self
```

After somebody, until it is 1 m away or touches them.

**Parameters**

- `entity`: `Entity`
- `speed`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
