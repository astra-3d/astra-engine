---
title: "MotionsError"
description: "Why movements could not be read."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/motions.rs"
generated: true
---

# MotionsError

```rust
use ae_gem_animation::MotionsError;
```

Why movements could not be read.

## Variants

### Read

The file cannot be read or breaks the rules of glTF.

- `Error`

### Damaged

The file is damaged.

- `&'static str`

### Unlike

The movements are for a body that is built in another way.

## Traits

`Debug`, `Display`, `Error`
