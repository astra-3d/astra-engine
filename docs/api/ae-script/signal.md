---
title: "Signal"
description: "What the player has done with something of the interface of a game."
kind: "enum"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Signal

```rust
use astra_engine_client::script::Signal;
```

What the player has done with something of the interface of a game.

## Variants

### Clicked

A button was clicked.

### Changed

A slider was moved to this value.

- `f32`

### Written

The player wrote something else into a field.

### Entered

The player pressed Enter in a field.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
