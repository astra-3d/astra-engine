---
title: "ServerSettings"
description: "What a server may send."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# ServerSettings

```rust
use ae_gem_replication::ServerSettings;
```

What a server may send.

## Fields

### bytes_per_second

`u32`

Bytes to one client per second, on average, with what the network adds to each
datagram. What has to wait is sent later, with the values that it has then.

### focus

`f32`

How much more often there is news about what is right at the [`Viewpoint`](viewpoint.md) than about
what is at the edge of its radius, about. At 1 the distance does not count.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
