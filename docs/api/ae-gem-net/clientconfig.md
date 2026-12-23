---
title: "ClientConfig"
description: "How a ClientLink finds its server."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/client.rs"
generated: true
---

# ClientConfig

```rust
use ae_gem_net::ClientConfig;
```

How a [`ClientLink`](clientlink.md) finds its server.

## Fields

### address

`SocketAddr`

Where the server is.

### name

`String`

The name in the certificate of the server.

### certificate

`Vec<u8>`

The certificate of the server in DER. No other server is trusted.

### protocol

[`Protocol`](protocol.md)

What the server has to agree on.

### token

`Vec<u8>`

Says who the player is. The server decides what it looks like.

### congestion

[`Congestion`](congestion.md)

How it sends when packets get lost.

## Traits

`Clone`, `Debug`
