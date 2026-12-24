---
title: "Bar"
description: "How much there is of something, such as health."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Bar

```rust
use ae_gem_ui_client::Bar;
```

How much there is of something, such as health.

An entity that gets it also gets `Place`.

## Fields

### value

`f32`

How much there is.

### most

`f32`

How much there can be.

### color

`[f32; 4]`

The colour of what there is.

### back

`[f32; 4]`

The colour of what is missing.

### round

`f32`

The radius of its corners.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
