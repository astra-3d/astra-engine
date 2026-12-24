---
title: "Stress"
description: "How hard-pressed somebody is, from 0 to 1."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/director.rs"
generated: true
---

# Stress

```rust
use ae_gem_ai::Stress;
```

How hard-pressed somebody is, from 0 to 1. Put it on players, so that a [`Director`](director.md) knows
how they are doing.

It rises with each enemy who has noticed them and is near, and falls when nobody has. Scripts
add to it with [`Directs::add_stress`](directs.md#add_stress), such as when they are hurt.

An entity that gets it also gets `Transform`.

## Functions

### level

```rust
fn level(&self) -> f32
```

How hard-pressed they are, from 0 to 1.

**Returns** `f32`

### add

```rust
fn add(&mut self, amount: f32)
```

Adds some, or takes some away if it is less than 0.

**Parameters**

- `amount`: `f32`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
