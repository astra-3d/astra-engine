---
title: "FilmCamera"
description: "A camera that is only in the film."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# FilmCamera

```rust
use ae_gem_film::FilmCamera;
```

A camera that is only in the film.

## Fields

### name

`String`

Its name, that no other one of the film has.

### place

[`Vec<Key<Vec3>>`](../ae-gem-animation/key.md)

Where it is, in metres from the middle of the world, or from whom it follows.

### turn

[`Vec<Key<Quat>>`](../ae-gem-animation/key.md)

How it is turned. It looks along -Z.

### angle

[`Vec<Key<f32>>`](../ae-gem-animation/key.md)

How much it sees from the bottom to the top, in degrees. Without a key 40.

### follows

[`Option<Who>`](who.md)

It goes along with an object.

### looks_at

[`Option<Who>`](who.md)

It is always turned to an object, whatever its keys say.

### above

`f32`

How many metres above the place of that object it looks.

### shake

`f32`

How much it trembles, as if somebody held it. 1 is a calm hand.

## Functions

### pose

```rust
fn pose(
    &self,
    time: f32,
    follows: Option<Vec3>,
    looks_at: Option<Vec3>,
) -> (Vec3, Quat, f32)
```

Where it is, how it is turned, and its angle in degrees. `follows` and `looks_at` are where
those objects are, if they are there.

**Parameters**

- `time`: `f32`
- `follows`: `Option<Vec3>`
- `looks_at`: `Option<Vec3>`

**Returns** `(Vec3, Quat, f32)`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
