---
title: "Used"
description: "Said to the scripts of a thing when somebody begins to use it, and when they end."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/uses.rs"
generated: true
---

# Used

```rust
use ae_gem_ai::Used;
```

Said to the scripts of a thing when somebody begins to use it, and when they end.

## Fields

### who

`Entity`

Who uses it.

### what

`Arc<str>`

What for.

### number

`u16`

At which one of its places.

### is_over

`bool`

Whether it is over.

## Traits

`Clone`, `Debug`, `PartialEq`
