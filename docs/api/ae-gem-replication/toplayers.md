---
title: "ToPlayers"
description: "Sends events to players, at the end of the tick."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/message.rs"
generated: true
---

# ToPlayers

```rust
use ae_gem_replication::ToPlayers;
```

Sends events to players, at the end of the tick. They arrive once and in order, together
with entities that appear in the same tick.

## Functions

### send

```rust
fn send<T: Serialize + 'static>(&mut self, client: ClientId, event: &T)
```

Tells a player something. If they have left, nothing happens.

#### Panics

If the type was not named with [`Replicate::event`](replicate.md#event).

**Parameters**

- `client`: [`ClientId`](../ae-gem-net/clientid.md)
- `event`: `&T`

## Traits

`Component`, `Debug`, `Default`, `Resource`
