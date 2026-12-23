---
title: "Traffic"
description: "How much has been sent or has arrived."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/rehearsal.rs"
generated: true
---

# Traffic

```rust
use ae_gem_net::Traffic;
```

How much has been sent or has arrived.

## Fields

### count

`u64`

Messages and datagrams, or packets on a real network.

### bytes

`u64`

Bytes in them, without what the network adds.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
