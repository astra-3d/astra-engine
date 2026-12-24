---
title: "Seen"
description: "Which camera is seen: the one before with the part of the one now, from 0 to 1."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Seen

```rust
use ae_gem_film::Seen;
```

Which camera is seen: the one before with the part of the one now, from 0 to 1. None is that of
the game.

## Fields

### before

`Option<Option<usize>>`

The camera before, while one goes over to the other.

### now

`Option<usize>`

The camera.

### part

`f32`

How much of it is seen.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
