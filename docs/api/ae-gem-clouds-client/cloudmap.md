---
title: "CloudMap"
description: "Paints the weather of a part of the world."
kind: "resource"
package: "ae-gem-clouds-client"
source: "gems/clouds/client/src/lib.rs"
generated: true
---

# CloudMap

```rust
use ae_gem_clouds_client::CloudMap;
```

Paints the weather of a part of the world. Insert it as a resource.

## Fields

### image

[`Image`](../ae-render/image.md)

Red is [`Clouds::coverage`](clouds.md#coverage) of the place, green [`Clouds::kind`](clouds.md#kind), blue
[`Clouds::rain`](clouds.md#rain), and alpha how much of this replaces the usual weather. x goes to the
right and z down. Make it with [`ImageKind::Data`], and with alpha 0 at the edge.

[`ImageKind::Data`]: astra_engine_client::render::ImageKind::Data

### middle

[`Position`](../ae-world/position.md)

Where the middle of the image is. It stays there, and the wind blows through it.

### size

`f32`

How many metres wide and long the image is.

## Traits

`Clone`, `Component`, `Debug`, `Resource`
