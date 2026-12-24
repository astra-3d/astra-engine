---
title: "Side"
description: "On whose side somebody is."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/sense.rs"
generated: true
---

# Side

```rust
use ae_gem_ai::Side;
```

On whose side somebody is. Those with [`Senses`](senses.md) notice whoever is on another side.

An entity that gets it also gets `Transform`.

## Fields

### visible

`f32`

How well others see it: 1 as usual, 0.3 for somebody who sneaks, and 0 for nobody at all.

## Functions

### new

```rust
fn new(name: &str) -> Self
```

Somebody who is seen as usual.

**Parameters**

- `name`: `&str`

**Returns** `Self`

### name

```rust
fn name(&self) -> &str
```

The name of the side, such as "Monsters".

**Returns** `&str`

### is_same

```rust
fn is_same(&self, other: &Self) -> bool
```

Whether both are on the same side.

**Parameters**

- `other`: `&Self`

**Returns** `bool`

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
