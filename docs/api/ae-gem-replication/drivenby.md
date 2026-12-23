---
title: "DrivenBy"
description: "On a server, the client that moves this entity."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/drive.rs"
generated: true
---

# DrivenBy

```rust
use ae_gem_replication::DrivenBy;
```

On a server, the client that moves this entity. It has to have a component that is a
[`Drive`](drive.md), and a client moves one entity at a time. Only the server decides this.

## Fields

### 0

[`ClientId`](../ae-gem-net/clientid.md)

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Eq`, `PartialEq`
