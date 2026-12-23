---
title: "Allies"
description: "Players with one of these Groups get the components of this entity that are for allies."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# Allies

```rust
use ae_gem_replication::Allies;
```

Players with one of these [`Groups`](groups.md) get the components of this entity that are for
allies. It does not decide who sees the entity: that is [`Audience`](audience.md).

## Fields

### 0

`u64`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
