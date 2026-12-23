---
title: "Player"
description: "A client, as an entity of the server."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# Player

```rust
use ae_gem_replication::Player;
```

A client, as an entity of the server. It is there while the client is connected.

Give it a [`Viewpoint`](viewpoint.md), or the client only sees entities without a place.

## Fields

### client

[`ClientId`](../ae-gem-net/clientid.md)

The connection.

### id

[`PlayerId`](../ae-gem-net/playerid.md)

Who it is.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Eq`, `PartialEq`
