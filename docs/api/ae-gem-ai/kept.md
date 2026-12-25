---
title: "Kept"
description: "What a Brain knows, to go on with it at another time."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Kept

```rust
use ae_gem_ai::Kept;
```

What a [`Brain`](brain.md) knows, to go on with it at another time.

## Fields

### state

`String`

The innermost state.

### values

`BTreeMap<String, f32>`

All numbers that are its own.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
