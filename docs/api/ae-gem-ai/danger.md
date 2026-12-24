---
title: "Danger"
description: "Makes everything around an entity dangerous."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/danger.rs"
generated: true
---

# Danger

```rust
use ae_gem_ai::Danger;
```

Makes everything around an entity dangerous. Those with [`Senses`](senses.md) notice it
when they see it, and their scripts can run away with [`dodge`](tactics.md#dodge). Nobody
chooses cover or a place to shoot from in it.

It hurts nobody by itself.

An entity that gets it also gets `Transform`.

## Fields

### reach

`f32`

How far it reaches, in metres.

### left

`f32`

How many seconds it goes on. Then this component goes away. It can be endless.

## Functions

### new

```rust
fn new(reach: f32) -> Self
```

One that stays until somebody takes it away.

**Parameters**

- `reach`: `f32`

**Returns** `Self`

### lasting

```rust
fn lasting(reach: f32, seconds: f32) -> Self
```

One that is over after some seconds.

**Parameters**

- `reach`: `f32`
- `seconds`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
