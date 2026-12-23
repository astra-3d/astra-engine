---
title: "Meetings"
description: "Who is told what in this tick."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Meetings

```rust
use astra_engine_client::script::Meetings;
```

Who is told what in this tick. Whoever notices touches fills it before
[`Reactions`](reactions.md), and empties it in the next tick.

## Fields

### 0

[`Vec<(Entity, Meeting)>`](meeting.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
