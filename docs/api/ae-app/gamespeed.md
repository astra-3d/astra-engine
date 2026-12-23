---
title: "GameSpeed"
description: "How fast the time of the game goes: 1 is as usual, 0.5 is slow motion, and at 0 there are no ticks at all."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# GameSpeed

```rust
use astra_engine::prelude::*;
```

How fast the time of the game goes: 1 is as usual, 0.5 is slow motion, and at 0 there are no
ticks at all. It stays between 0 and 10. The length of a tick does not change, only how many
there are.

## Fields

### 0

`f32`

## Functions

### scale

```rust
fn scale(self, real: Duration) -> Duration
```

How much time passes in the game in a real time.

**Parameters**

- `real`: `Duration`

**Returns** `Duration`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
