---
title: "ClipError"
description: "Why a clip could not be used."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/clip.rs"
generated: true
---

# ClipError

```rust
use ae_gem_animation::ClipError;
```

Why a clip could not be used.

## Variants

### Read

The file cannot be read.

- `Error`

### Text

The file is not a clip.

- `Error`

### Unknown

It names something that the model does not have: what it is, and the name.

- `&'static str`
- `String`

### Length

Its length is less than 0, no number or more than ten minutes.

### Model

Its model, or the movements of it, cannot be used.

- [`MotionsError`](motionserror.md)

## Traits

`Debug`, `Display`, `Error`
