---
title: "OpenError"
description: "Why a world was not opened."
kind: "enum"
package: "ae-gem-net"
source: "gems/net/shared/src/worlds.rs"
generated: true
---

# OpenError

```rust
use ae_gem_net::OpenError;
```

Why a world was not opened.

## Variants

### Unknown

There is no kind with this name.

- `&'static str`

### Broken

Its gems do not fit together, or it panicked while it started.

- `String`

### TickRate

Its ticks have another length than those of the other worlds. Clients could not go
from one to the other.

### TooMany

There are as many as there may be: see [`Worlds::most`](worlds.md#most).

## Traits

`Debug`, `Display`, `Error`
