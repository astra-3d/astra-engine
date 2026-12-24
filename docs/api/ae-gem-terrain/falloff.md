---
title: "Falloff"
description: "How a brush gets weaker towards its edge."
kind: "enum"
package: "ae-gem-terrain"
source: "gems/terrain/shared/src/sculpt.rs"
generated: true
---

# Falloff

```rust
use ae_gem_terrain::Falloff;
```

How a brush gets weaker towards its edge.

## Variants

### Smooth

Soft at both ends.

### Straight

Straight, as a cone.

### Round

Round on top, as a ball.

### Sharp

Sharp in the middle.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
