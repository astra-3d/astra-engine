---
title: "Regrouped"
description: "Who was put into something else or taken out, and when."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/family.rs"
generated: true
---

# Regrouped

```rust
use astra_engine::scene::Regrouped;
```

Who was put into something else or taken out, and when. It is only kept if somebody has added
it, who then also empties it, as scripts do.

## Fields

### 0

`Vec<(Entity, Tick)>`

## Traits

`Component`, `Debug`, `Default`, `Resource`
