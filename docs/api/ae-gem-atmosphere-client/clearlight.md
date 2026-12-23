---
title: "ClearLight"
description: "The light of the sun and the sky at the ground, if there were no clouds."
kind: "resource"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/lib.rs"
generated: true
---

# ClearLight

```rust
use ae_gem_atmosphere_client::ClearLight;
```

The light of the sun and the sky at the ground, if there were no clouds.

## Fields

### sun

`[f32; 3]`

Linear red, green and blue of the sun.

### sky

`[f32; 3]`

Of the sky, as in `Sun::ambient`.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
