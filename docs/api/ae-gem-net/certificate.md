---
title: "Certificate"
description: "What a client recognises a server by."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/transport.rs"
generated: true
---

# Certificate

```rust
use ae_gem_net::Certificate;
```

What a client recognises a server by.

## Functions

### self_signed

```rust
fn self_signed(name: &str) -> Result<Self>
```

Makes a new one, for development and for servers whose clients get a copy of it.

#### Errors

If `name` cannot be the name of a server.

**Parameters**

- `name`: `&str`

**Returns** `Result<Self>`

### from_der

```rust
fn from_der(certificate: Vec<u8>, key: Vec<u8>) -> Self
```

Uses a certificate in DER, and its private key in PKCS 8.

**Parameters**

- `certificate`: `Vec<u8>`
- `key`: `Vec<u8>`

**Returns** `Self`

### der

```rust
fn der(&self) -> &[u8]
```

The public part, which clients need.

**Returns** `&[u8]`

## Traits

`Clone`, `Debug`
