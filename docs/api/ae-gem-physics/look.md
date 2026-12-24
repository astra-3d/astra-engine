---
title: "Look"
description: "What a question looks at."
kind: "struct"
package: "ae-gem-physics"
source: "gems/physics/shared/src/physics.rs"
generated: true
---

# Look

```rust
use ae_gem_physics::Look;
```

What a question looks at.

## Fields

### except

`Option<Entity>`

Without this one and everything that belongs to its body, such as whoever asks.

### triggers

`bool`

Also at triggers.

### layers

`u32`

Only at colliders in these layers.

### only_still

`bool`

Only at what others have to walk round, such as floors, walls, doors and lifts: no free
bodies and no characters.

## Functions

### except

```rust
fn except(entity: Entity) -> Self
```

At everything solid except one.

**Parameters**

- `entity`: `Entity`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `Default`
