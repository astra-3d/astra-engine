---
title: "Known"
description: "What somebody knows about another one."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/sense.rs"
generated: true
---

# Known

```rust
use ae_gem_ai::Known;
```

What somebody knows about another one.

## Fields

### who

`Entity`

Whom.

### place

[`Position`](../ae-world/position.md)

Where they were noticed last.

### speed

`Vec3`

How they moved then, in m/s. To search in the right direction, and to aim ahead.

### sure

`f32`

How sure it is, from 0 to 1. Only from 1 on it knows who that is. A noise gives a half.

### is_seen

`bool`

Whether it sees them at this moment.

### how

[`How`](how.md)

How it noticed them last.

### age

`f32`

How many seconds ago that was.

## Functions

### is_sure

```rust
fn is_sure(&self) -> bool
```

Whether it knows who that is, and does not only suspect something.

**Returns** `bool`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
