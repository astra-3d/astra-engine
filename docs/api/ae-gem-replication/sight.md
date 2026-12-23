---
title: "Sight"
description: "Finds entities that players name in their commands."
kind: "struct"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# Sight

```rust
use ae_gem_replication::Sight;
```

Finds entities that players name in their commands.

## Functions

### entity

```rust
fn entity(&self, client: ClientId, id: NetId) -> Option<Entity>
```

The entity with this name, if this client sees it. Others can only be guessed, and a
rule that takes them would tell players about what is hidden.

It can have been despawned since the end of the last tick.

**Parameters**

- `client`: [`ClientId`](../ae-gem-net/clientid.md)
- `id`: [`NetId`](netid.md)

**Returns** `Option<Entity>`

## Traits

`ReadOnlySystemParam`, `SystemParam`
