---
title: "Protocol"
description: "What both sides have to agree on."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/lib.rs"
generated: true
---

# Protocol

```rust
use ae_gem_net::Protocol;
```

What both sides have to agree on. Others are refused, and told why.

## Fields

### version

`u32`

Raised by a game when old clients can no longer play.

### types

`u64`

A hash of the types that are sent.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
