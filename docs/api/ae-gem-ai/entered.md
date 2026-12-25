---
title: "Entered"
description: "Said to the scripts of an object whose Brain has come into another state."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Entered

```rust
use ae_gem_ai::Entered;
```

Said to the scripts of an object whose [`Brain`](brain.md) has come into another state.

## Fields

### path

`Vec<Arc<str>>`

The states in which it is now, from the outside to the inside.

### before

`Option<Arc<str>>`

The innermost one in which it was. None in the beginning.

## Functions

### is

```rust
fn is(&self, state: &str) -> bool
```

Whether it is in a state now, or in one inside of it.

**Parameters**

- `state`: `&str`

**Returns** `bool`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
