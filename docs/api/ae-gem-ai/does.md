---
title: "Does"
description: "How a piece of a plan goes."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/plans.rs"
generated: true
---

# Does

```rust
use ae_gem_ai::Does;
```

How a piece of a plan goes.

## Variants

### Done

It has done what it should.

### Failed

It cannot do it. The plan tries something else.

### Busy

It goes on in the next tick.

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `From`, `Hash`, `PartialEq`
