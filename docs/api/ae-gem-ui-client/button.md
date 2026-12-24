---
title: "Button"
description: "Something to click on."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Button

```rust
use ae_gem_ui_client::Button;
```

Something to click on. Scripts on it, or on anything that it is inside of, are told with
`on_click`.

An entity that gets it also gets `Place, Shaped`.

## Fields

### text

`String`

What it says.

### size

`f32`

How large the letters are.

### ink

`[f32; 4]`

The colour of the letters.

### color

`[f32; 4]`

The colour of the button.

### round

`f32`

The radius of its corners.

### is_off

`bool`

Whether it cannot be clicked for now.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
