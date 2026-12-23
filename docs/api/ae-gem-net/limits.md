---
title: "Limits"
description: "What a client may do before it is disconnected."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/host.rs"
generated: true
---

# Limits

```rust
use ae_gem_net::Limits;
```

What a client may do before it is disconnected.

## Fields

### clients

`usize`

How many can be connected at once. Others are refused.

### message_bytes

`usize`

Bytes in one message from a client.

### messages_per_second

`u32`

Messages from one client per second, on average over a few seconds.

### datagrams_per_second

`u32`

Datagrams from one client per second. Any more are ignored, so it has to be more than
the ticks per second, for each of which replication sends one.

### greeting

`Duration`

The time to say who they are.

## Traits

`Clone`, `Copy`, `Debug`, `Default`
