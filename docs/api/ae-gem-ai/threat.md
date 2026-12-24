---
title: "Threat"
description: "A Danger at its place."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/danger.rs"
generated: true
---

# Threat

```rust
use ae_gem_ai::Threat;
```

A [`Danger`](danger.md) at its place.

## Fields

### who

`Entity`

What is dangerous.

### place

[`Position`](../ae-world/position.md)

Where it is.

### reach

`f32`

How far it reaches, in metres.

### left

`f32`

How many seconds are left.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
