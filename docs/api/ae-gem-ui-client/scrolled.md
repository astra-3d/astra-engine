---
title: "Scrolled"
description: "How far a Panel that scrolls is scrolled, in points."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Scrolled

```rust
use ae_gem_ui_client::Scrolled;
```

How far a [`Panel`](panel.md) that scrolls is scrolled, in points.

## Fields

### by

`f32`

How far it is now.

### goal

`f32`

Where it is going.

### part

`Option<f32>`

A place between 0, the beginning, and 1, the end, for the next picture.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
