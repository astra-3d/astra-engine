---
title: "Ease"
description: "How something goes from its beginning to its end."
kind: "enum"
package: "ae-script"
source: "crates/ae-script/src/motion.rs"
generated: true
---

# Ease

```rust
use astra_engine::prelude::*;
```

How something goes from its beginning to its end. As a field of a script it can be chosen
in the editor.

## Variants

### Gentle

Begins and ends gently, as [`ease`](index.md#ease) does.

### Even

Always as fast.

### SlowStart

Begins slowly and gets faster.

### SlowEnd

Begins fast and gets slower.

### RunUp

Takes a little run-up in the other direction.

### Overshoot

Goes a little too far and comes back.

### Swing

Swings around its end like something on a rubber band.

### Bounce

Falls to its end and bounces there.

## Constants

### ALL

```rust
const ALL: &'static [Self] = _;
```

All of them, in their order.

## Functions

### at

```rust
fn at(self, part: f32) -> f32
```

How far it is after this part of the time. Both go from 0 to 1, but the result can be
outside of that in between.

**Parameters**

- `part`: `f32`

**Returns** `f32`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Eq`, `Field`, `Hash`, `PartialEq`, `Serialize`
