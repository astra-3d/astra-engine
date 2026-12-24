---
title: "Signals"
description: "What the player has done in this frame, and with which entity."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Signals

```rust
use astra_engine_client::script::Signals;
```

What the player has done in this frame, and with which entity. Whoever draws the interface
replaces it in each frame before [`Answers`](answers.md).

## Fields

### 0

[`Vec<(Entity, Signal)>`](signal.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
