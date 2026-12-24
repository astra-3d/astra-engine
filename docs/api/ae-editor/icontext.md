---
title: "IconText"
description: "The laid-out icon, kept from frame to frame."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/look.rs"
generated: true
---

# IconText

```rust
use ae_editor::IconText;
```

The laid-out icon, kept from frame to frame.

## Functions

### paint

```rust
fn paint(
    &mut self,
    cx: &mut PaintCx<'_>,
    icon: Icon,
    at: Point,
    size: f32,
    color: Color,
)
```

Draws an icon of this size around a point.

**Parameters**

- `cx`: `&mut PaintCx<'_>`
- `icon`: [`Icon`](icon.md)
- `at`: `Point`
- `size`: `f32`
- `color`: `Color`

## Traits

`Default`
