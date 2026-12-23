---
title: "TickPace"
description: "How fast real time goes on for this application, for clients that have to stay in step with a server."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# TickPace

```rust
use astra_engine::app::TickPace;
```

How fast real time goes on for this application, for clients that have to stay in step
with a server. 1 is as usual, and it stays between 0.95 and 1.05. The length of a tick for
the simulation does not change.

## Fields

### 0

`f32`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
