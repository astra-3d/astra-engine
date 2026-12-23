---
title: "Audience"
description: "Only players with one of these Groups get to know about this entity."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/server.rs"
generated: true
---

# Audience

```rust
use ae_gem_replication::Audience;
```

Only players with one of these [`Groups`](groups.md) get to know about this entity. Without it,
everyone does. To the others nothing is sent, so a modified client cannot show it.

## Fields

### 0

`u64`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
