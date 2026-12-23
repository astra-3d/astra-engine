---
title: "ClientId"
description: "One connection."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/lib.rs"
generated: true
---

# ClientId

```rust
use ae_gem_net::ClientId;
```

One connection. It is never used again after the client has left.

## Functions

### number

```rust
fn number(self) -> u64
```

For logs, and to recognise it later.

**Returns** `u64`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`
