---
title: "Field"
description: "A type that a field in the editor can have: f32, i32, u32, bool, String, Vec3, Hue and Target."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Field

```rust
use astra_engine_client::script::Field;
```

A type that a field in the editor can have: `f32`, `i32`, `u32`, `bool`,
`String`, `Vec3`, [`Hue`](hue.md) and [`Target`](target.md).

## What it needs

### End

```rust
type End;
```

What a range has at its ends. Nothing for types without a range.
