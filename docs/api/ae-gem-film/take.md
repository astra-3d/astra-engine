---
title: "Take"
description: "A movement that somebody does."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Take

```rust
use ae_gem_film::Take;
```

A movement that somebody does.

## Fields

### at

`f32`

When it begins, in seconds.

### long

`f32`

How long it is done.

### motion

`String`

The name of the movement.

### speed

`f32`

How fast it is.

### fade

`f32`

It takes so many seconds to go over to it, and back.

### repeats

`bool`

It begins again at its end.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
