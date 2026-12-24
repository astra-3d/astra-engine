---
title: "Remember"
description: "The part of FixedLast in which the renderer remembers where everything is after a tick."
kind: "systemset"
package: "ae-look"
source: "crates/ae-look/src/smooth.rs"
generated: true
---

# Remember

```rust
use astra_engine::look::Remember;
```

The part of `FixedLast` in which the renderer remembers where
everything is after a tick. What moves things near the end of a tick runs before it.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `SystemSet`
