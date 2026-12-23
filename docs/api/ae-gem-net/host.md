---
title: "Host"
description: "Accepts clients, on threads of its own."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/host.rs"
generated: true
---

# Host

```rust
use ae_gem_net::Host;
```

Accepts clients, on threads of its own. Dropping it disconnects everyone.

## Functions

### start

```rust
fn start(settings: HostConfig) -> Result<(Self, ServerLink)>
```

Starts to accept clients.

#### Errors

If the address is taken, or the certificate and its key do not fit.

**Parameters**

- `settings`: [`HostConfig`](hostconfig.md)

**Returns** [`Result<(Self, ServerLink)>`](serverlink.md)

### address

```rust
fn address(&self) -> SocketAddr
```

Where it listens.

**Returns** `SocketAddr`

## Traits

`Debug`, `Drop`
