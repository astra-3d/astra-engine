---
title: "Gradient"
description: "Colours that turn into each other, from 0 to 1: for the sky of a day, or a bar that gets red."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/curve.rs"
generated: true
---

# Gradient

```rust
use astra_engine::prelude::*;
```

Colours that turn into each other, from 0 to 1: for the sky of a day, or a bar that gets red.

```rust
use ae_script::{Gradient, Hue};

let health = Gradient::new(&[(0.0, Hue::hex(0xFF0000)), (1.0, Hue::hex(0x00FF00))]);
assert_eq!(health.at(0.5), Hue([0.5, 0.5, 0.0]));
```

## Functions

### new

```rust
fn new(colors: &[(f32, Hue)]) -> Self
```

One with these colours. Their order does not matter.

**Parameters**

- `colors`: [`&[(f32, Hue)]`](hue.md)

**Returns** `Self`

### at

```rust
fn at(&self, at: f32) -> Hue
```

The colour there. Without colours it is white.

**Parameters**

- `at`: `f32`

**Returns** [`Hue`](hue.md)

### points

```rust
fn points(&self) -> &[GradientPoint]
```

Its colours in their order.

**Returns** [`&[GradientPoint]`](gradientpoint.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `Field`, `PartialEq`, `Serialize`
