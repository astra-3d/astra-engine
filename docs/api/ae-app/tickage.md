---
title: "TickAge"
description: "How long before the end of the real time that has passed the running tick was due."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# TickAge

```rust
use astra_engine::app::TickAge;
```

How long before the end of the real time that has passed the running tick was due. With
the time now, that gives a moment which does not depend on how late a thread wakes up.
It is 0 in [`App::run_ticks`](app.md#run_ticks).

## Fields

### 0

`Duration`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
