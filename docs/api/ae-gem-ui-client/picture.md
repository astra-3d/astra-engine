---
title: "Picture"
description: "A picture from a file."
kind: "component"
package: "ae-gem-ui-client"
source: "gems/ui/client/src/parts.rs"
generated: true
---

# Picture

```rust
use ae_gem_ui_client::Picture;
```

A picture from a file.

An entity that gets it also gets `Place`.

## Fields

### image

`Option<(GpuLayer, [u32; 2])>`

The pixels, and how many there are across and down.

### round

`f32`

The radius of its corners.

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
