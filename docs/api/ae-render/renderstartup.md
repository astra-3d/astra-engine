---
title: "RenderStartup"
description: "Runs once, when Gpu and RenderGraph have just been created and before the first frame is drawn."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/schedule.rs"
generated: true
---

# RenderStartup

```rust
use astra_engine_client::prelude::*;
```

Runs once, when [`Gpu`](gpu.md) and [`RenderGraph`](rendergraph.md) have just been created and before the first
frame is drawn. Gems create their pipelines and add their passes here.

It is not part of `Startup`, because on some systems there is no device before the
window is open.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `Hash`, `PartialEq`, `ScheduleLabel`
