---
title: "Set"
description: "What something of a task is set to."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Set

```rust
use ae_gem_ai::Set;
```

What something of a task is set to.

## Variants

### Switch

On or off.

- `bool`

### Number

A number.

- `f32`

### Vector

Three numbers, such as a way.

- `[f32; 3]`

### Text

A text, or the name of a value.

- `String`

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
