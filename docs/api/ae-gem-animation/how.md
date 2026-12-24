---
title: "How"
description: "How a value goes on from a key to the next one."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/keys.rs"
generated: true
---

# How

```rust
use ae_gem_animation::How;
```

How a value goes on from a key to the next one.

## Variants

### Soft

In a curve through all keys, which never goes further than they do.

### Even

Always as fast.

### Hold

Not at all. It jumps at the next key.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Eq`, `PartialEq`, `Serialize`
