---
title: "Pattern"
description: "An object with a file of its own, which is chosen in the editor, for Me::spawn_pattern."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/field.rs"
generated: true
---

# Pattern

```rust
use astra_engine::prelude::*;
```

An object with a file of its own, which is chosen in the editor, for
[`Me::spawn_pattern`](me.md#spawn_pattern). It is empty until then.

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

`Clone`, `Debug`, `Default`, `Deserialize`, `Eq`, `Field`, `PartialEq`, `Serialize`
