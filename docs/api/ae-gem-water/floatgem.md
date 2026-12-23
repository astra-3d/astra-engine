---
title: "FloatGem"
description: "Moves everything that has a Hull with the water, in every tick."
kind: "gem"
package: "ae-gem-water"
source: "gems/water/shared/src/floating.rs"
generated: true
---

# FloatGem

```rust
use ae_gem_water::FloatGem;
```

Moves everything that has a [`Hull`](hull.md) with the water, in every tick. Add it next to
[`WaterGem`](watergem.md) if the project needs it, and keep the resource [`Moment`](moment.md) at
the time of the shared clock.

## Traits

`Gem`
