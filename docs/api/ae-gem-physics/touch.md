---
title: "Touch"
description: "Two colliders that began or stopped to touch in the last tick."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/physics.rs"
generated: true
---

# Touch

```rust
use ae_gem_physics::Touch;
```

Two colliders that began or stopped to touch in the last tick.

## Fields

### entities

`[Entity; 2]`

The entities with the colliders.

### begins

`bool`

Whether they touch now, or no longer.

### is_trigger

`bool`

Whether one of them is a trigger.

### place

[`Option<Position>`](../ae-world/position.md)

Where. Only known when solid ones begin to touch.

### normal

`Vec3`

The way out of the second one, towards the first. Zero without a place.

### speed

`f32`

How fast they moved towards each other, in m/s.

## Functions

### other

```rust
fn other(&self, own: Entity) -> Option<Entity>
```

The other one, as one of them sees it.

**Parameters**

- `own`: `Entity`

**Returns** `Option<Entity>`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
