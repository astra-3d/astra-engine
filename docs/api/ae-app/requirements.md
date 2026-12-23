---
title: "Requirements"
description: "The gems that a gem cannot work without."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/gem.rs"
generated: true
---

# Requirements

```rust
use astra_engine::prelude::*;
```

The gems that a gem cannot work without.

## Functions

### gem

```rust
fn gem<G: Gem>(&mut self) -> &mut Self
```

Requires the gem `G`.

**Returns** `&mut Self`

## Traits

`Default`
