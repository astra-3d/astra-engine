---
title: "Pointed"
description: "What is under the pointer: the nearest thing with a collider."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/event.rs"
generated: true
---

# Pointed

```rust
use astra_engine::script::Pointed;
```

What is under the pointer: the nearest thing with a collider. Whoever knows where things are,
such as physics, sets it in each frame before [`Answers`](answers.md).

## Fields

### 0

`Option<Entity>`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Resource`
