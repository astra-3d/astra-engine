---
title: "Congestion"
description: "How fast a connection sends when packets get lost."
kind: "enum"
package: "ae-gem-net"
source: "gems/net/shared/src/transport.rs"
generated: true
---

# Congestion

```rust
use ae_gem_net::Congestion;
```

How fast a connection sends when packets get lost.

## Variants

### Steady

Like [`Cubic`](congestion.md#cubic), but never slower than a game needs. The budget of the
game says how much is sent.

### Cubic

The usual way in the internet. It takes every loss for a full line and slows down, so
state arrives late on lines that lose packets.

### Bbr

Goes by the measured speed of the line. It is steady when packets get lost, but quinn
calls its version experimental.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
