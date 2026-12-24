---
title: "Instances"
description: "Which entity is which instance, and what has disappeared since the last frame."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/sync.rs"
generated: true
---

# Instances

```rust
use astra_engine_client::render::Instances;
```

Which entity is which instance, and what has disappeared since the last frame.

## Functions

### id

```rust
fn id(&self, entity: Entity) -> Option<InstanceId>
```

The instance that shows an entity.

**Parameters**

- `entity`: `Entity`

**Returns** [`Option<InstanceId>`](instanceid.md)

## Traits

`Component`, `Default`, `Resource`
