---
title: "Refused"
description: "A player was sent to a world that is full or closed, and stays."
kind: "message"
package: "ae-gem-replication"
source: "gems/replication/shared/src/luggage.rs"
generated: true
---

# Refused

```rust
use ae_gem_replication::Refused;
```

A player was sent to a world that is full or closed, and stays.

## Fields

### player

`Entity`

The entity with the [`Player`](player.md).

### to

[`WorldId`](../ae-gem-net/worldid.md)

Where they could not go.

## Traits

`Clone`, `Copy`, `Debug`, `Message`
