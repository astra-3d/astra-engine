---
title: "Curve"
description: "A number that depends on another one, set by points in the editor: how hard a hit is after so many metres, or how much experience the next level needs."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/curve.rs"
generated: true
---

# Curve

```rust
use astra_engine::prelude::*;
```

A number that depends on another one, set by points in the editor: how hard a hit is after so
many metres, or how much experience the next level needs.

It goes softly through all points and never beyond them. Before the first and after the last
it stays as it is there.

```rust
use ae_script::Curve;

let harm = Curve::new(&[(0.0, 50.0), (10.0, 40.0), (30.0, 0.0)]);
assert_eq!(harm.at(10.0), 40.0);
assert_eq!(harm.at(100.0), 0.0);
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A curve through these points: where, and how much. |
| [`at`](#at) | What it is there. |
| [`range`](#range) | Where it begins and ends. |
| [`points`](#points) | Its points in their order. |

### new

```rust
fn new(points: &[(f32, f32)]) -> Self
```

A curve through these points: where, and how much. Their order does not matter.

**Parameters**

- `points`: `&[(f32, f32)]`

**Returns** `Self`

### at

```rust
fn at(&self, at: f32) -> f32
```

What it is there. Without points it is 0.

**Parameters**

- `at`: `f32`

**Returns** `f32`

### range

```rust
fn range(&self) -> Option<RangeInclusive<f32>>
```

Where it begins and ends. Nothing without points.

**Returns** `Option<RangeInclusive<f32>>`

### points

```rust
fn points(&self) -> &[CurvePoint]
```

Its points in their order.

**Returns** [`&[CurvePoint]`](curvepoint.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `Field`, `PartialEq`, `Serialize`
