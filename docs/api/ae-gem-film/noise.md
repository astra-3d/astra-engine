---
title: "Noise"
description: "A sound."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Noise

```rust
use ae_gem_film::Noise;
```

A sound.

## Fields

### at

`f32`

When it begins, in seconds.

### long

`f32`

It is ended after so many seconds.

### file

`String`

The path of its file in the project.

### volume

`f32`

How loud it is. 1 is as in the file.

### from

[`Option<Who>`](who.md)

It is heard from an object. Otherwise everywhere, like music.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
