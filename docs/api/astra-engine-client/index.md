---
title: "astra-engine-client"
description: "Astra Engine for programs with a window: everything in astra-engine, and drawing."
source: "crates/astra-engine-client"
generated: true
---

# astra-engine-client

Astra Engine for programs with a window: everything in `astra-engine`, and drawing.

Clients and the `-client` crates of gems depend on this. Servers and shared crates
depend on `astra-engine`, which has no graphics. They are two crates and not a feature,
because Cargo merges features and would bring the renderer into a server.

```rust
use astra_engine_client::prelude::*;

fn main() -> AppExit {
    App::new().add_gem(ClientGem::default()).run()
}
```

It also has everything of [astra-engine](../astra-engine/index.md).

## Structs

| Name | What it is |
|---|---|
| [`ClientGem`](clientgem.md) | The window and the renderer of a client. |
