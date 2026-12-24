---
title: "Spark"
description: "An effect, such as smoke."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Spark

```rust
use ae_gem_film::Spark;
```

An effect, such as smoke.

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

### on

[`Option<Who>`](who.md)

It follows an object.

### place

`[f32; 3]`

Where it is, in metres from the middle of the world, or from that object.

### size

`f32`

How large its particles are. 1 is as in the file.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
