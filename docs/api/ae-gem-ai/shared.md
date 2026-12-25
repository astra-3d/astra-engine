---
title: "Shared"
description: "What squads and the whole world know together."
kind: "resource"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Shared

```rust
use ae_gem_ai::Shared;
```

What squads and the whole world know together.

## Functions

### world

```rust
fn world(&self, name: &str) -> Thing
```

What everybody in the world knows under a name.

**Parameters**

- `name`: `&str`

**Returns** [`Thing`](thing.md)

### set_world

```rust
fn set_world(&mut self, name: &str, to: impl Into<Thing>)
```

Changes what everybody in the world knows under a name.

**Parameters**

- `name`: `&str`
- `to`: [`impl Into<Thing>`](thing.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
