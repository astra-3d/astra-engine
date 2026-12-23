---
title: "Field"
description: "A type that a field in the editor can have: f32, i32, u32, bool, String, Vec3, Hue, Target, ScenePath, and those that choices! declares."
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
`String`, `Vec3`, [`Hue`](hue.md), [`Target`](target.md), [`ScenePath`](scenepath.md), and those that
[`choices!`](index.md#choices) declares.

## What it needs

### End

```rust
type End;
```

What a range has at its ends. Nothing for types without a range.
