---
title: "Inside"
description: "What is directly inside of an entity, kept in step with every Child."
kind: "component"
package: "ae-scene"
source: "crates/ae-scene/src/family.rs"
generated: true
---

# Inside

```rust
use astra_engine_client::scene::Inside;
```

What is directly inside of an entity, kept in step with every [`Child`](child.md).

## Functions

### iter

```rust
fn iter(&self) -> impl DoubleEndedIterator<Item = Entity> + '_
```

The children, in the order in which they came.

**Returns** `impl DoubleEndedIterator<Item = Entity> + '_`

## Traits

`Component`, `Debug`, `Default`
