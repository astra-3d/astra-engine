---
title: "Atmosphere"
description: "What the air is like."
kind: "resource"
package: "ae-gem-atmosphere-client"
source: "gems/atmosphere/client/src/lib.rs"
generated: true
---

# Atmosphere

```rust
use ae_gem_atmosphere_client::Atmosphere;
```

What the air is like. Change it at any time.

## Fields

### sun

`[f32; 3]`

The sun outside of the air. With the default, a white wall at noon has a brightness
of about 1.

### haze

`f32`

How much dust and mist there is. With 1, the air is as clear as on a mountain. With 20
one sees about 40 km far, and with 100 about 9 km. A change takes some 30 ms, so do not
change it in every frame.

### ground

`[f32; 3]`

The colour of the ground that is seen where nothing is drawn, below the horizon.

### tint

`[f32; 3]`

Makes the blue of the sky and of the haze brighter by day, but not the light that comes
from it. With [1, 1, 1] the sky is as dark a blue as over high mountains.

### night

`[f32; 3]`

Light that is there at night too.

### adapt

`f32`

How far exposure follows the light: 0 leaves `Look::exposure` alone, and with 1 all
times of the day are equally bright.

### overcast

`f32`

How much of the sky clouds hide, from 0 to 1. The gem with the clouds sets it. The
light from above turns gray with it.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
