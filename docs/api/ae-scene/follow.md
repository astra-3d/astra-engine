---
title: "Follow"
description: "The part of FixedUpdate and Update in which children move to where their parents have gone."
kind: "systemset"
package: "ae-scene"
source: "crates/ae-scene/src/family.rs"
generated: true
---

# Follow

```rust
use astra_engine_client::scene::Follow;
```

The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which
children move to where their parents have gone. What moves things runs before it, or its
children come one step late.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
