---
title: "Happened"
description: "What scripts hear when a moment of a graph comes, such as a foot that comes down."
kind: "struct"
package: "ae-gem-animation-client"
source: "gems/animation/client/src/part.rs"
generated: true
---

# Happened

```rust
use ae_gem_animation_client::Happened;
```

What scripts hear when a [moment](../ae-gem-animation/moment.md) of a graph comes, such as a foot
that comes down. The object that moves hears it, and all that it is inside of.

```rust
use ae_gem_animation_client::Happened;
use astra_engine_client::prelude::*;

script! {
    /// Is heard when it walks.
    pub struct Steps {}
}

impl Script for Steps {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, _me: &mut Me, happened: &Happened| {
            if &*happened.what == "step" {
                log::info!("step");
            }
        });
    }
}
```

## Fields

### what

`Arc<str>`

The name of the moment.

### who

`Entity`

Whose movement it was.

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
