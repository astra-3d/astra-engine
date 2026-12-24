---
title: "Layer"
description: "States of which one is on at a time, for the body or a part of it."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Layer

```rust
use ae_gem_animation::Layer;
```

States of which one is on at a time, for the body or a part of it.

## Fields

### joint

`String`

The joint that it moves, with all below it. The whole body if it is empty.

### much

[`Much`](much.md)

How much it counts, from 0 to 1.

### added_to

`String`

If it is not empty, movements are added to what is there, as far as they differ from the
beginning of this one. That is good for aiming, breathing and being hit.

### states

[`Vec<State>`](state.md)

The first one is on in the beginning.

### ways

[`Vec<Way>`](way.md)

The first one in the list that can be gone is taken.

### at

`Option<[f32; 2]>`

Where an editor shows the ways that begin in every state.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
