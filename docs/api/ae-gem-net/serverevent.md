---
title: "ServerEvent"
description: "What happens to the clients of a server."
kind: "enum"
package: "ae-gem-net"
source: "gems/net/shared/src/host.rs"
generated: true
---

# ServerEvent

```rust
use ae_gem_net::ServerEvent;
```

What happens to the clients of a server.

## Variants

### Joined

A client is connected, or comes from another world. The bytes are what the player
brings along: see [`ServerLink::hand_over`](serverlink.md#hand_over). Newcomers have none.

- [`ClientId`](clientid.md)
- [`PlayerId`](playerid.md)
- `Bytes`

### Left

A client is gone, and why. A world of [`Worlds`](worlds.md) gives what the player
has to [`ServerLink::hand_over`](serverlink.md#hand_over), and gets it back if they return in time.

- [`ClientId`](clientid.md)
- `String`

### Leaving

There is a place for the client in the world that it was sent to. When all that it has
said until now is dealt with, [`ServerLink::hand_over`](serverlink.md#hand_over) lets it go. True if it goes
with [`ServerLink::cross`](serverlink.md#cross).

- [`ClientId`](clientid.md)
- `bool`

### Refused

The client cannot go to this world, which is full or closed, and stays.

- [`ClientId`](clientid.md)
- [`WorldId`](worldid.md)

### Message

A message, in the order in which the client sent them.

- [`ClientId`](clientid.md)
- `Bytes`

### Datagram

A datagram.

- [`ClientId`](clientid.md)
- `Bytes`

## Traits

`Debug`
