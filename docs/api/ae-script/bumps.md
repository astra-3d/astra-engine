---
title: "Bumps"
description: "What characters walk against in this tick."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Bumps

```rust
use astra_engine::script::Bumps;
```

What characters walk against in this tick. Whoever moves them replaces it before
[`Reactions`](reactions.md).

## Fields

### 0

[`Vec<(Entity, Collision)>`](collision.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
