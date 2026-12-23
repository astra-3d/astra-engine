---
title: "Objects"
description: "The same as entity_of for systems."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/family.rs"
generated: true
---

# Objects

```rust
use astra_engine_client::scene::Objects;
```

The same as [`entity_of`](index.md#entity_of) for systems.

## Functions

### entity

```rust
fn entity(&self, from: Entity, id: ObjectId) -> Option<Entity>
```

Which entity an object is, for something `from` the same scene.

**Parameters**

- `from`: `Entity`
- `id`: [`ObjectId`](objectid.md)

**Returns** `Option<Entity>`

## Traits

`ReadOnlySystemParam`, `SystemParam`
