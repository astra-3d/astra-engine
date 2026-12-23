---
title: "StatusPage"
description: "A small web server with one thread."
kind: "struct"
package: "ae-gem-status"
source: "gems/status/shared/src/page.rs"
generated: true
---

# StatusPage

```rust
use ae_gem_status::StatusPage;
```

A small web server with one thread. Clones are the same page, and it closes with the last.

## Functions

### listen

```rust
fn listen(address: SocketAddr) -> Result<Self>
```

Opens the page. Port 0 takes a free one.

#### Errors

If the address is taken or not allowed.

**Parameters**

- `address`: `SocketAddr`

**Returns** `Result<Self>`

### address

```rust
fn address(&self) -> SocketAddr
```

Where it listens.

**Returns** `SocketAddr`

## Traits

`Clone`, `Debug`
