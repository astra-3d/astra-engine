---
title: "TickStats"
description: "How well the application keeps up."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# TickStats

```rust
use astra_engine::prelude::*;
```

How well the application keeps up.

## Fields

### last

`Duration`

Real time the previous tick took.

### dropped

`u64`

Ticks skipped because the application was too slow.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Resource`
