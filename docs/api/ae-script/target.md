---
title: "Target"
description: "Another object of the scene, which is chosen in the editor."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Target

```rust
use astra_engine::prelude::*;
```

Another object of the scene, which is chosen in the editor. Unlike a name, it stays right
when that object is renamed. [`Me::target`](me.md#target) gives its entity.

## Constants

### NONE

```rust
const NONE: Self = _;
```

Nothing, until something is chosen.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Eq`, `Field`, `PartialEq`, `Serialize`
