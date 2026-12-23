---
title: "To"
description: "Who gets to know a component."
kind: "enum"
package: "ae-gem-replication"
source: "gems/replication/shared/src/registry.rs"
generated: true
---

# To

```rust
use ae_gem_replication::To;
```

Who gets to know a component. To the others not even its existence is told.

## Variants

### Everyone

Everyone who sees the entity.

### Allies

Its [`Owner`](owner.md) and players with one of its [`Allies`](allies.md), such
as the health of a team.

### Owner

Only its [`Owner`](owner.md), such as what a character carries.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
