---
title: "Scripts"
description: "The part of FixedUpdate and Update in which scripts run."
kind: "systemset"
package: "ae-script"
source: "crates/ae-script/src/run.rs"
generated: true
---

# Scripts

```rust
use astra_engine_client::script::Scripts;
```

The part of [`FixedUpdate`](../ae-app/fixedupdate.md) and [`Update`](../ae-app/update.md) in which scripts run. Children follow their
parents after it.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
