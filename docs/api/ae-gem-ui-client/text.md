---
title: "Text"
description: "A text."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Text

```rust
use ae_gem_ui_client::Text;
```

A text.

An entity that gets it also gets `Place, Shaped`.

## Fields

### text

`String`

What it says.

### size

`f32`

How large the letters are.

### color

`[f32; 4]`

Their colour.

### is_bold

`bool`

Whether they are bold.

### align

`f32`

Where lines are if it is wider than they are: 0 is left, 0.5 the middle and 1 right.

### has_shadow

`bool`

Whether it has a shadow, so that it can be read over anything.

### font

`Option<Arc<Path>>`

A font of the project.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
