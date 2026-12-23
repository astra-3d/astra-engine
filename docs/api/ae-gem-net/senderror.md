---
title: "SendError"
description: "Why something was not sent."
kind: "enum"
package: "ae-gem-net"
source: "gems/net/shared/src/lib.rs"
generated: true
---

# SendError

```rust
use ae_gem_net::SendError;
```

Why something was not sent.

## Variants

### Closed

The connection is closed.

### TooLarge

It is larger than what can be sent in this way.

### Empty

A message needs at least one byte.

### Full

The other side does not keep up. A datagram is gone, and after a message the
connection is closed, because messages must not get lost.

## Traits

`Clone`, `Copy`, `Debug`, `Display`, `Eq`, `Error`, `PartialEq`
