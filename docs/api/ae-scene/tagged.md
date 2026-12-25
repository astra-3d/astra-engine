---
title: "Tagged"
description: "Which entities have which Tags."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/tags.rs"
generated: true
---

# Tagged

```rust
use astra_engine::scene::Tagged;
```

Which entities have which [`Tags`](tags.md). It is kept in step by itself.

## Functions

### all

```rust
fn all(&self, tag: &str) -> impl Iterator<Item = Entity> + '_
```

All entities with a word, in the order in which they got it.

**Parameters**

- `tag`: `&str`

**Returns** `impl Iterator<Item = Entity> + '_`

## Traits

`Component`, `Debug`, `Default`, `Resource`
