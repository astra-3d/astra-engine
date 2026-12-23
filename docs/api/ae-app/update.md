---
title: "Update"
description: "Runs every frame, after the ticks that were due."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# Update

```rust
use astra_engine::prelude::*;
```

Runs every frame, after the ticks that were due. Only applications with a window have
frames. Read input and move cameras here; rules belong in [`FixedUpdate`](fixedupdate.md).

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`, `ScheduleLabel`
