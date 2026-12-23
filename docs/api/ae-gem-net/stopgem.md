---
title: "StopGem"
description: "Ends an application after the current tick when the process is asked to stop."
kind: "gem"
package: "ae-gem-net"
source: "gems/net/shared/src/stop.rs"
generated: true
---

# StopGem

```rust
use ae_gem_net::StopGem;
```

Ends an application after the current tick when the process is asked to stop. For servers
with one world; with [`Worlds`](worlds.md), use [`StopSignal`](stopsignal.md) and
[`close_all`](worlds.md#close_all).

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Gem`
