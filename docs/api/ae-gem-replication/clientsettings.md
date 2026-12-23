---
title: "ClientSettings"
description: "How a client shows what it gets."
kind: "resource"
package: "ae-gem-replication"
source: "gems/replication/shared/src/track.rs"
generated: true
---

# ClientSettings

```rust
use ae_gem_replication::ClientSettings;
```

How a client shows what it gets.

## Fields

### smooth

`bool`

Moves entities evenly between the places that arrive, a little behind the server.
Without it they jump to each new place, which is enough for a simulated client.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
