---
title: "EffectEnded"
description: "What scripts hear when an effect that is attached to their object has played to its end."
kind: "struct"
package: "ae-gem-vfx"
source: "gems/vfx/shared/src/lib.rs"
generated: true
---

# EffectEnded

```rust
use ae_gem_vfx::EffectEnded;
```

What scripts hear when an effect that is attached to their object has played to its end.
One that is stopped early, or that never ends, does not tell. Never on a server.

```rust
use ae_gem_vfx::EffectEnded;
use astra_engine::prelude::*;

script! {
    /// Goes when its smoke is gone.
    pub struct Smokes {}
}

impl Script for Smokes {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me: &mut Me, _: &EffectEnded| me.destroy());
    }
}
```

## Fields

### id

[`EffectId`](effectid.md)

Which asset it was.

### handle

[`Handle`](handle.md)

Which of the effects it was.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
