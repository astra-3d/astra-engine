---
title: "Panel"
description: "An area behind what is inside of it."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Panel

```rust
use ae_gem_ui_client::Panel;
```

An area behind what is inside of it. Colours of the interface are red, green, blue and opacity
as people write them.

An entity that gets it also gets `Place, Scrolled`.

## Fields

### color

`[f32; 4]`

Its colour.

### round

`f32`

The radius of its corners.

### border

`f32`

The width of the line around it.

### border_color

`[f32; 4]`

The colour of that line.

### inside

[`Inside`](inside.md)

How the things in it are arranged.

### gap

`f32`

The room between them.

### padding

`f32`

The room between them and its sides.

### stops_clicks

`bool`

Whether clicks stop at it, and do not reach the game behind.

### scrolls

`bool`

Whether what does not fit is reached with the wheel, instead of being outside of it.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
