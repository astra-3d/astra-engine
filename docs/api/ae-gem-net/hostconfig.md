---
title: "HostConfig"
description: "How a Host is set up."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/host.rs"
generated: true
---

# HostConfig

```rust
use ae_gem_net::HostConfig;
```

How a [`Host`](host.md) is set up.

## Fields

### address

`SocketAddr`

Where it listens. Port 0 takes any that is free.

### certificate

[`Certificate`](certificate.md)

What clients recognise it by.

### protocol

[`Protocol`](protocol.md)

What clients have to agree on.

### check

[`Box<dyn Fn(&[u8]) -> Result<PlayerId, String> + Send + Sync>`](playerid.md)

Who is let in. Nobody, unless this is changed.

### limits

[`Limits`](limits.md)

What clients may do.

### congestion

[`Congestion`](congestion.md)

How it sends when packets get lost.

## Functions

### new

```rust
fn new(address: SocketAddr, certificate: Certificate, protocol: Protocol) -> Self
```

The usual limits, and nobody is let in: set [`check`](hostconfig.md#check).

**Parameters**

- `address`: `SocketAddr`
- `certificate`: [`Certificate`](certificate.md)
- `protocol`: [`Protocol`](protocol.md)

**Returns** `Self`
