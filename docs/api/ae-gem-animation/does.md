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

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
