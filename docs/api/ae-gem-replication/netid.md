---
title: "NetId"
description: "Names an entity in the same way on the server and on its clients."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/lib.rs"
generated: true
---

# NetId

```rust
use ae_gem_replication::NetId;
```

Names an entity in the same way on the server and on its clients. It is never used again.
Commands and events can contain it: use [`Sight`](sight.md) on the server and [`Known`](known.md) on a client.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Deserialize`, `Eq`, `Hash`, `Ord`, `PartialEq`, `PartialOrd`, `Serialize`
