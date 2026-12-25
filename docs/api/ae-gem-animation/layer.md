---
title: "Layer"
description: "What the body or a part of it does."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Layer

```rust
use ae_gem_animation::Layer;
```

What the body or a part of it does.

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

### shares

`Vec<(String, f32)>`

How much it counts for some joints with all below them, from 0 to 1. Of two that hold the
same joint, the later one counts. So a blow can take the back a little, the chest more and
the arms all the way, or leave the left arm out.

### machine

[`Machine`](machine.md)

Its states.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
