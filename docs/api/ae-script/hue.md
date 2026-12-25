---
title: "Hue"
description: "A colour that is chosen in the editor: red, green and blue from 0 to 1, as people write them."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Hue

```rust
use astra_engine::prelude::*;
```

A colour that is chosen in the editor: red, green and blue from 0 to 1, as people write
them. [`linear`](hue.md#linear) is what lights and materials take.

## Fields

### 0

`[f32; 3]`

## Functions

### hex

```rust
const fn hex(rgb: u32) -> Self
```

A colour as in `Hue::hex(0xFF8800)`.

**Parameters**

- `rgb`: `u32`

**Returns** `Self`

### linear

```rust
fn linear(self) -> [f32; 3]
```

The colour in linear light.

**Returns** `[f32; 3]`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Field`, `From`, `PartialEq`, `Serialize`
