---
title: "Child"
description: "Moves along with another entity."
kind: "component"
package: "ae-scene"
source: "crates/ae-scene/src/family.rs"
generated: true
---

# Child

```rust
use astra_engine_client::scene::Child;
```

Moves along with another entity. [`Follow`](follow.md) keeps it in its place, and what moves the
entity itself moves it within its parent.

## Functions

### local

```rust
fn local(&self) -> Affine3A
```

Its place within the parent, in the units of the parent.

**Returns** `Affine3A`

### parent

```rust
fn parent(&self) -> Entity
```

What it moves along with.

**Returns** `Entity`

## Traits

`Clone`, `Component`, `Copy`, `Debug`
