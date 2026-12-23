---
title: "Rules"
description: "How a component travels."
kind: "struct"
package: "ae-gem-replication"
source: "gems/replication/shared/src/registry.rs"
generated: true
---

# Rules

```rust
use ae_gem_replication::Rules;
```

How a component travels.

```rust
// Only for the owner, and at most twice per second.
let rules = Rules::to(To::Owner).at_most(2.0);
```

## Fields

### to

[`To`](to.md)

Who gets it.

### per_second

`Option<f32>`

How often a new value counts, if not in every tick. The last one always arrives.
Whether an entity has the component at all is told at once.

## Functions

### to

```rust
fn to(to: To) -> Self
```

Only these get it.

**Parameters**

- `to`: [`To`](to.md)

**Returns** `Self`

### at_most

```rust
fn at_most(self, per_second: f32) -> Self
```

Saves bytes for something that changes more often than players need to know.

**Parameters**

- `per_second`: `f32`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
