---
title: "Sides"
description: "What all sides are to each other."
kind: "resource"
package: "ae-gem-ai"
source: "gems/ai/shared/src/relations.rs"
generated: true
---

# Sides

```rust
use ae_gem_ai::Sides;
```

What all sides are to each other.

```rust
use ae_gem_ai::{Relation, Side, Sides};

let mut sides = Sides::default();
sides.set("Villagers", "Guards", Relation::Friends);
let [guard, villager, wolf] = ["Guards", "Villagers", "Wolves"].map(Side::new);
assert_eq!(sides.of(&guard, &villager), Relation::Friends);
assert_eq!(sides.of(&guard, &wolf), Relation::Enemies);
```

## Functions

### set

```rust
fn set(&mut self, one: &str, other: &str, relation: Relation)
```

Changes what two sides are to each other, by their names. It holds for both.

**Parameters**

- `one`: `&str`
- `other`: `&str`
- `relation`: [`Relation`](relation.md)

### of

```rust
fn of(&self, one: &Side, other: &Side) -> Relation
```

What two are to each other. Those of the same side are friends.

**Parameters**

- `one`: [`&Side`](side.md)
- `other`: [`&Side`](side.md)

**Returns** [`Relation`](relation.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
