---
title: "Known"
description: "The entities of the server that this client knows."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/client.rs"
generated: true
---

# Known

```rust
use ae_gem_replication::Known;
```

The entities of the server that this client knows.

## Functions

### entity

```rust
fn entity(&self, id: NetId) -> Option<Entity>
```

The entity with this name.

**Parameters**

- `id`: [`NetId`](netid.md)

**Returns** `Option<Entity>`

### server_tick

```rust
fn server_tick(&self) -> u32
```

The newest tick of the server that has arrived.

**Returns** `u32`

## Traits

`Component`, `Debug`, `Default`, `Resource`
