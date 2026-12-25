---
title: "ModelPath"
description: "A model of the project, which is chosen in the editor."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# ModelPath

```rust
use astra_engine::prelude::*;
```

A model of the project, which is chosen in the editor. It is empty until then.

`me.set("shape", "model", self.model.clone())` shows it.

## Fields

### 0

`String`

## Constants

### NONE

```rust
const NONE: Self = _;
```

None, until one is chosen.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `Eq`, `Field`, `From`, `PartialEq`, `Serialize`
