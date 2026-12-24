---
title: "Noise"
description: "Something that can be heard."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/sense.rs"
generated: true
---

# Noise

```rust
use ae_gem_ai::Noise;
```

Something that can be heard.

## Fields

### who

`Entity`

Who made it.

### place

[`Position`](../ae-world/position.md)

Where.

### reach

`f32`

How far away it is heard, in metres. Behind walls it is half as far.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
