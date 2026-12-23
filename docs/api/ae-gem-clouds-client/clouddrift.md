---
title: "CloudDrift"
description: "How far the wind has carried the clouds."
kind: "resource"
package: "ae-gem-clouds-client"
source: "gems/clouds/client/src/lib.rs"
generated: true
---

# CloudDrift

```rust
use ae_gem_clouds_client::CloudDrift;
```

How far the wind has carried the clouds. The gem moves it by [`Clouds::wind`](clouds.md#wind). Two players
with the same values and the same [`Clouds`](clouds.md) see the same sky.

## Fields

### moved

`[f64; 2]`

In metres along x and z.

### age

`f64`

How many seconds clouds have changed their shape for.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`, `Resource`
