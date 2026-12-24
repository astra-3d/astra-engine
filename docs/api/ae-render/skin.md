---
title: "Skin"
description: "How a corner hangs on bones: up to four of them, and how much each counts, in parts of 255."
kind: "struct"
package: "ae-render"
source: "crates/ae-render/src/scene/pose.rs"
generated: true
---

# Skin

```rust
use astra_engine_client::render::Skin;
```

How a corner hangs on bones: up to four of them, and how much each counts, in parts of 255.

## Fields

### bones

`[u8; 4]`

Places in [`Rig::bones`](rig.md#bones).

### weights

`[u8; 4]`

Together 255.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Pod`, `Zeroable`
