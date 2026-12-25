---
title: "Way"
description: "A way from one state to another."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Way

```rust
use ae_gem_ai::Way;
```

A way from one state to another.

## Fields

### from

`Vec<String>`

The states in which it begins, or none for all of them.

### to

`String`

The state to which it leads.

### back

`bool`

It leads back to the state in which it was before. `to` counts if there is none.

### when

[`Vec<Test>`](test.md)

All of these have to be so. Without any it is gone when the state is over.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
