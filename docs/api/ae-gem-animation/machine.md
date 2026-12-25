---
title: "Machine"
description: "States of which one is on at a time, and the ways between them."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Machine

```rust
use ae_gem_animation::Machine;
```

States of which one is on at a time, and the ways between them.

## Fields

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
