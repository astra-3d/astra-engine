---
title: "Onto"
description: "What plants are put on."
kind: "enum"
package: "ae-gem-vegetation"
source: "gems/vegetation/shared/src/gardener.rs"
generated: true
---

# Onto

```rust
use ae_gem_vegetation::Onto;
```

What plants are put on.

## Variants

### Land

The land. They follow it when it is shaped later.

### Any

Whatever is there. The function gets a place and says what that is.

- [`&'a mut dyn FnMut(Position) -> Option<Surface>`](../ae-world/position.md)

## Traits

`Debug`
