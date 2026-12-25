---
title: "Own"
description: "Something that a behaviour remembers under a name."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Own

```rust
use ae_gem_ai::Own;
```

Something that a behaviour remembers under a name.

## Fields

### name

`String`

Its name.

### holds

[`Holds`](holds.md)

What it is.

### first

`f32`

The number that it is in the beginning.

### drifts

`f32`

How much more it gets in a second, such as hunger, or less than 0 for what goes by.

### low

`Option<f32>`

It never gets less than this.

### high

`Option<f32>`

It never gets more than this.

### whose

[`Whose`](whose.md)

Who has it together.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
