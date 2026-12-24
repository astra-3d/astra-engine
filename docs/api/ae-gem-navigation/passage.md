---
title: "Passage"
description: "A way that is not simply walked."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/mark.rs"
generated: true
---

# Passage

```rust
use ae_gem_navigation::Passage;
```

A way that is not simply walked. It begins at the feet of its entity.

```rust
use ae_gem_navigation::{How, Passage};
use astra_engine::prelude::*;

// Up a ladder of 4 m. Its end is on the roof, not at the edge.
let ladder = Passage::new(How::Climb, Vec3::new(1.0, 4.0, 0.0));
// Down from a wall, but not up again.
let ledge = Passage { is_both: false, ..Passage::new(How::Drop, Vec3::new(1.5, -3.0, 0.0)) };
```

An entity that gets it also gets `Transform`.

## Fields

### how

[`How`](how.md)

How one gets through.

### to

`Vec3`

Where it ends, seen from the entity and turned with it.

### is_both

`bool`

One can go back too. Nobody falls up, so that does not matter for [`How::Drop`](how.md#drop).

### is_open

`bool`

Nobody takes it as long as it is not open. For something that is locked or broken.

### cost

`f32`

How much longer it seems than it is, in metres. With more, other ways are taken first.

### object

`Option<Entity>`

The door or the lift. Without one, the entity itself is asked.

## Functions

### new

```rust
fn new(how: How, to: Vec3) -> Self
```

An open one, for both ways.

**Parameters**

- `how`: [`How`](how.md)
- `to`: `Vec3`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
