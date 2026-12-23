---
title: "TickTime"
description: "The tick that is running."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# TickTime

```rust
use astra_engine::prelude::*;
```

The tick that is running.

## Fields

### tick

`u64`

The number of the tick. The first is 1, and it is 0 during [`Startup`](startup.md).

### delta

`Duration`

Simulated time per tick. It never varies, so results do not depend on the machine.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Resource`
