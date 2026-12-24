---
title: "Slider"
description: "A number that the player sets."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Slider

```rust
use ae_gem_ui_client::Slider;
```

A number that the player sets. Scripts are told with
`on_change`.

An entity that gets it also gets `Place`.

## Fields

### value

`f32`

What it is set to.

### range

`[f32; 2]`

The least and the greatest.

### step

`f32`

It goes in steps of this size. 0 is without steps.

### color

`[f32; 4]`

The colour of its filled side.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
