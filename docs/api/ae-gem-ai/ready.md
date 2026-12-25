---
title: "Ready"
description: "A behaviour that can be followed."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/ready.rs"
generated: true
---

# Ready

```rust
use ae_gem_ai::Ready;
```

A behaviour that can be followed. All who do the same share one.

## Functions

### new

```rust
fn new(behaviour: &Behaviour, can: &Abilities) -> Result<Self, MindError>
```

Finds everything that a behaviour names. Files inside of it have to be there already, see
[`Behaviour::whole`](behaviour.md#whole).

#### Errors

If something is not there, or it makes no sense.

**Parameters**

- `behaviour`: [`&Behaviour`](behaviour.md)
- `can`: [`&Abilities`](abilities.md)

**Returns** [`Result<Self, MindError>`](minderror.md)

### value_names

```rust
fn value_names(&self) -> impl Iterator<Item = &str>
```

The names of all values.

**Returns** `impl Iterator<Item = &str>`

## Traits

`Debug`
