---
title: "Begins"
description: "How the first of several states is chosen."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Begins

```rust
use ae_gem_ai::Begins;
```

How the first of several states is chosen.

## Variants

### First

The first in the list.

### Best

The one with the highest score. It goes on looking, and changes to another one if that is
clearly better.

### Random

Any of them.

### Last

The one in which it was the last time.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Eq`, `PartialEq`, `Serialize`
