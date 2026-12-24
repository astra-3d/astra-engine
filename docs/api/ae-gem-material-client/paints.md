---
title: "Paints"
description: "Brushes for Me."
kind: "trait"
package: "ae-gem-material-client"
source: "gems/material/client/src/paint.rs"
generated: true
---

# Paints

```rust
use ae_gem_material_client::Paints;
```

Brushes for [`Me`](../ae-script/me.md).

## What it needs

### paint

```rust
fn paint(&mut self, what: Entity, at: Vec3, brush: &Brush) -> bool
```

Paints an object at a place, such as a footprint on the ground or a burn on a wall:
`me.paint(ground, me.position(), &Brush { radius: 0.2, ..Brush::default() })`. The place
is counted as `Me::position` is.

**Parameters**

- `what`: `Entity`
- `at`: `Vec3`
- `brush`: [`&Brush`](brush.md)

**Returns** `bool`
