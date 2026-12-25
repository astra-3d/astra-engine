---
title: "Field"
description: "A type that a field in the editor can have: f32, i32, u32, bool, String, Vec2, Vec3, Hue, Curve, Gradient, ranges as in 1.0..=3.0, Target, Pattern, ScenePath, ModelPath, those that choices! and group! declare, and a Vec of any of them."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Field

```rust
use astra_engine::script::Field;
```

A type that a field in the editor can have: `f32`, `i32`, `u32`, `bool`,
`String`, `Vec2`, `Vec3`, [`Hue`](hue.md), [`Curve`](curve.md),
[`Gradient`](gradient.md), ranges as in `1.0..=3.0`, [`Target`](target.md), [`Pattern`](pattern.md), [`ScenePath`](scenepath.md), [`ModelPath`](modelpath.md), those
that [`choices!`](index.md#choices) and [`group!`](index.md#group) declare, and a `Vec` of any of
them.

## What it needs

### End

```rust
type End;
```

What a range has at its ends. Nothing for types without a range.
