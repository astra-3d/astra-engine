---
title: "SkyboxPlace"
description: "Where a Skybox is."
kind: "enum"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/skybox.rs"
generated: true
---

# SkyboxPlace

```rust
use ae_gem_atmosphere_client::SkyboxPlace;
```

Where a [`Skybox`](skybox.md) is.

## Variants

### Behind

Outside of the air, like stars, planets and nebulas. By day the sky outshines it, and
at the horizon it fades.

### Instead

In place of the computed sky, without a computed disc of the sun. Its light also
becomes the light of the sky on the ground, and far things fade into its colours.
`Sun::direction` should be where the picture has its sun.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
