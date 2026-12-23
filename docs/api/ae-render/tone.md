---
title: "Tone"
description: "What happens to light that is too bright for a screen."
kind: "enum"
package: "ae-render"
source: "crates/ae-render/src/tone.rs"
generated: true
---

# Tone

```rust
use astra_engine_client::render::Tone;
```

What happens to light that is too bright for a screen.

## Variants

### Neutral

It is pressed together at the bright end and turns white. Other colours stay nearly
as they are.

### Plain

It is cut off. For tools that need exact colours.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
