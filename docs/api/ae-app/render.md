---
title: "Render"
description: "Runs every frame after Update, and draws."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# Render

```rust
use astra_engine::prelude::*;
```

Runs every frame after [`Update`](update.md), and draws. Systems here must not change the
simulation.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`, `ScheduleLabel`
