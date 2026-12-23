---
title: "ReplicationSet"
description: "The parts of a tick in which this gem works."
kind: "systemset"
package: "ae-gem-replication"
source: "gems/replication/shared/src/lib.rs"
generated: true
---

# ReplicationSet

```rust
use ae_gem_replication::ReplicationSet;
```

The parts of a tick in which this gem works.

## Variants

### Receive

In [`FixedUpdate`](../ae-app/fixedupdate.md): takes in what has arrived. Rules run after it.

### Drive

In [`FixedUpdate`](../ae-app/fixedupdate.md), after it: moves what players [`Drive`](drive.md).

### Send

In [`FixedLast`](../ae-app/fixedlast.md): sends what has changed. It sees what ran before it.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
