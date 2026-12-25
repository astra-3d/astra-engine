---
title: "Score"
description: "A part of how much a state matters: 0 where the value is from, and 1 where it is to."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Score

```rust
use ae_gem_ai::Score;
```

A part of how much a state matters: 0 where the value is `from`, and 1 where it is `to`.

## Fields

### of

[`Much`](much.md)

What is looked at.

### from

`f32`

Here it does not matter at all.

### to

`f32`

Here it matters most.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
