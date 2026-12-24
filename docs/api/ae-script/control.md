---
title: "Control"
description: "Something that the player can do, and what it is done with."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/controls.rs"
generated: true
---

# Control

```rust
use astra_engine_client::script::Control;
```

Something that the player can do, and what it is done with.

## Fields

### name

`String`

What scripts call it, such as `Jump`.

### by

[`Vec<Press>`](press.md)

Any of these does it.

## Traits

`Clone`, `Debug`, `Deserialize`, `Eq`, `PartialEq`, `Serialize`
