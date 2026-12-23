---
title: "Map"
description: "A map whose regions are worlds of the same Worlds."
kind: "struct"
package: "ae-gem-replication"
source: "gems/replication/shared/src/region.rs"
generated: true
---

# Map

```rust
use ae_gem_replication::Map;
```

A map whose regions are worlds of the same [`Worlds`](../ae-gem-net/worlds.md). Each gets a
[`Region`](region.md) when it is built.

## Functions

### new

```rust
fn new(sight: f32) -> Self
```

`sight` is the largest radius of a [`Viewpoint`](viewpoint.md) on this map, in
metres. A region should be several times as wide, because everything so near to a
border is known on both sides.

**Parameters**

- `sight`: `f32`

**Returns** `Self`

## Traits

`Clone`
