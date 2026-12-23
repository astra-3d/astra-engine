---
title: "ClientEvent"
description: "What happens to a connection."
kind: "enum"
package: "ae-gem-net"
source: "gems/net/shared/src/client.rs"
generated: true
---

# ClientEvent

```rust
use ae_gem_net::ClientEvent;
```

What happens to a connection.

## Variants

### Joined

The server has let the player in.

- [`PlayerId`](playerid.md)

### Moved

The player is in another world of the server now. Everything that follows is about
that one, and what was known about the last one does not count any more.

### Closed

The connection has ended or never began, and why. Nothing follows.

- `String`

### Message

A message, in the order in which the server sent them.

- `Bytes`

### Datagram

A datagram.

- `Bytes`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
