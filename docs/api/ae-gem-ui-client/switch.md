---
title: "Switch"
description: "Something that the player turns on and off."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Switch

```rust
use ae_gem_ui_client::Switch;
```

Something that the player turns on and off. Scripts are told with
`on_change`, with 1 or 0.

An entity that gets it also gets `Place, Shaped`.

## Fields

### is_on

`bool`

Whether it is on.

### text

`String`

What it says beside it.

### size

`f32`

How large the letters are.

### ink

`[f32; 4]`

The colour of the letters.

### color

`[f32; 4]`

Its colour while it is on.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
