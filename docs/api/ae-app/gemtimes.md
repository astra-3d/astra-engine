---
title: "GemTimes"
description: "The time spent in the systems of each gem since the application started."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/gem_time.rs"
generated: true
---

# GemTimes

```rust
use astra_engine::prelude::*;
```

The time spent in the systems of each gem since the application started.

Present once timing is on, see [`App::time_gems`](app.md#time_gems). It covers the
systems a gem adds while it is built. Applying commands, run conditions and observers
are not included. If systems run at the same time, the sum can exceed the tick.

## Functions

### iter

```rust
fn iter(&self) -> impl Iterator<Item = (GemInfo, Duration)>
```

Every gem with its total time, in the order the gems were built.

**Returns** [`impl Iterator<Item = (GemInfo, Duration)>`](geminfo.md)

## Traits

`Component`, `Debug`, `Resource`
