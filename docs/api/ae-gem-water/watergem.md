---
title: "WaterGem"
description: "Keeps Waves in step with Sea, and Bodies with entities that have a Lake or a River."
kind: "gem"
package: "ae-gem-water"
source: "gems/water/shared/src/lib.rs"
generated: true
---

# WaterGem

```rust
use ae_gem_water::WaterGem;
```

Keeps [`Waves`](waves.md) in step with [`Sea`](sea.md), and [`Bodies`](bodies.md) with entities that have a [`Lake`](lake.md) or a
[`River`](river.md).

It adds the resources [`Bed`](bed.md), which is deep everywhere, and [`Moment`](moment.md), unless they are
there already. The project sets the moment from its shared clock.

## Traits

`Gem`
