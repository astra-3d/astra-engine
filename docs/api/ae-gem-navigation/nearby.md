---
title: "Nearby"
description: "A place that somebody can walk to."
kind: "struct"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/around.rs"
generated: true
---

# Nearby

```rust
use ae_gem_navigation::Nearby;
```

A place that somebody can walk to.

## Fields

### place

[`Position`](../ae-world/position.md)

A place on the ground.

### walk

`f32`

How far it is to walk there, in metres. In an [`Area`](area.md) that costs more, it
is more than that.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
