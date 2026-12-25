---
title: "Does"
description: "The movements of a state."
kind: "enum"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Does

```rust
use ae_gem_animation::Does;
```

The movements of a state.

## Variants

### Nothing

None. A layer leaves the body as it is, and the first one shows it at rest.

### Motion

One movement.

- `String`

### Line

A mix of the two that are next to a value.

- `by`: `String`. The value
- `motions`: `Vec<(f32, String)>`. At which value each movement is shown alone

### Plane

A mix by two values, such as how fast it goes ahead and to the side.

- `by`: `[String; 2]`. The values
- `motions`: `Vec<([f32; 2], String)>`. At which values each movement is shown alone

### Choose

Chooses by itself, some times in a second, where in all of these to go on: at the moment
that is most like the pose of now and the way that the character wants to go. Movements
that go somewhere, turn, start and stop are best, and they can be minutes long. It is for
the first layer, and the body needs two legs.

- `motions`: `Vec<String>`. The movements

### Inside

Has states of its own, such as jumping, flying and landing in "Air". It begins with the
first one. Ways that begin here can be gone in each of them, and are asked before those
inside.

- [`Machine`](machine.md)

### Junction

Nobody stays here: a place where ways meet. A way that leads here can only be gone if one
that begins here can be gone too, and then both are gone at once. So what many ways ask
has to be written only once.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
