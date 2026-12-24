---
title: "Actor"
description: "What an object does."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Actor

```rust
use ae_gem_film::Actor;
```

What an object does.

## Fields

### who

[`Who`](who.md)

Which object.

### waits

`bool`

Its scripts wait during the film, and those of everything inside of it.

### place

[`Vec<Key<Vec3>>`](../ae-gem-animation/key.md)

Where it is, in metres from the middle of the world.

### turn

[`Vec<Key<Quat>>`](../ae-gem-animation/key.md)

How it is turned.

### size

[`Vec<Key<Vec3>>`](../ae-gem-animation/key.md)

How large it is.

### takes

[`Vec<Take>`](take.md)

The movements of its body. One that begins later wins.

### faces

[`Vec<Take>`](take.md)

Movements that only its face does.

### settings

[`Vec<Setting>`](setting.md)

Settings of its parts.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
