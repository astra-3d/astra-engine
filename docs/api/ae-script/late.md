---
title: "Late"
description: "The part of Update for scripts that need to see where everything is in this frame, such as cameras."
kind: "systemset"
package: "ae-script"
source: "crates/ae-script/src/run.rs"
generated: true
---

# Late

```rust
use astra_engine_client::script::Late;
```

The part of [`Update`](../ae-app/update.md) for scripts that need to see where everything is in this frame, such
as cameras. Children have followed their parents by then.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
