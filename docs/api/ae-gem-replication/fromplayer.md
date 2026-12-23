---
title: "FromPlayer"
description: "What a player wants to do, on the server."
kind: "message"
package: "ae-gem-replication"
source: "gems/replication/shared/src/message.rs"
generated: true
---

# FromPlayer

```rust
use ae_gem_replication::FromPlayer;
```

What a player wants to do, on the server. Read them with a `MessageReader`, after
[`ReplicationSet::Receive`](replicationset.md#receive).

A client can be modified and send anything, at any time. Check that the player may do
this, and find entities with [`Sight`](sight.md).

## Fields

### player

`Entity`

The entity with the [`Player`](player.md).

### client

[`ClientId`](../ae-gem-net/clientid.md)

The connection.

### id

[`PlayerId`](../ae-gem-net/playerid.md)

Who it is.

### command

`T`

What they want.

## Traits

`Clone`, `Debug`, `Message`
