---
title: "ReelError"
description: "Why a film cannot be used."
kind: "enum"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# ReelError

```rust
use ae_gem_film::ReelError;
```

Why a film cannot be used.

## Variants

### Io

The file cannot be read.

- `Error`

### Format

It is not a film.

- `Error`

### Number

A number is not one, or its length is not possible.

## Traits

`Debug`, `Display`, `Error`
