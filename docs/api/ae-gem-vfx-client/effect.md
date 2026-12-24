---
title: "Effect"
description: "An effect at the place of an entity, which it follows."
kind: "component"
package: "ae-gem-vfx-client"
source: "gems/vfx/client/src/part.rs"
generated: true
---

# Effect

```rust
use ae_gem_vfx_client::Effect;
```

An effect at the place of an entity, which it follows. It ends with the component.

An entity that gets it also gets `Burns`.

## Fields

### file

`String`

The path of its file in the project.

### starts

`bool`

It begins as soon as it is there, and not only when a script says so.

### from

`f32`

How many seconds of it are over when it begins.

### size

`f32`

How large its particles are. 1 is as in the file.

### strength

`f32`

How bright it is. 1 is as in the file.

### color

`[f32; 3]`

Its colour is multiplied with this, in linear red, green and blue.

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`
