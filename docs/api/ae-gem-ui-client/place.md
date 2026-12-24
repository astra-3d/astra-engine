---
title: "Place"
description: "Where something of the interface is, and how large."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Place

```rust
use ae_gem_ui_client::Place;
```

Where something of the interface is, and how large. Lengths are in points: a screen is 1080
points high, however many pixels it has.

## Fields

### at

`[f32; 2]`

To which side it is put: 0 is left or top, 0.5 the middle, and 1 right or bottom.

### offset

`[f32; 2]`

How far it is moved from there, inwards.

### size

`[f32; 2]`

Its width and height. 0 is as large as what is in it.

### fills

`[bool; 2]`

Whether it takes all the room that there is, across and down.

### over

`Option<f32>`

Not at a side of the screen but over its place in the world, up to this distance.

### layer

`i32`

What has a higher number is in front.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
