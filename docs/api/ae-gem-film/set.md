---
title: "Set"
description: "A value of a Setting at a time."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Set

```rust
use ae_gem_film::Set;
```

A value of a [`Setting`](setting.md) at a time.

## Fields

### at

`f32`

In seconds.

### to

[`Value`](../ae-scene/value.md)

The value.

### how

[`How`](../ae-gem-animation/how.md)

How numbers, places and colours go on from here. Everything else jumps.

## Traits

`Clone`, `Debug`, `Deserialize`, `PartialEq`, `Serialize`
