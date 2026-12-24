---
title: "Shot"
description: "A time in which one camera is seen."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Shot

```rust
use ae_gem_film::Shot;
```

A time in which one camera is seen.

## Fields

### at

`f32`

When it begins, in seconds.

### long

`f32`

How long it is.

### camera

`String`

The name of the camera. That of the game, if it is empty.

### blend

`f32`

It takes so many seconds to go over from the camera before. 0 is a cut.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
