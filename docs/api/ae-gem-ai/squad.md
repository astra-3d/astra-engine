---
title: "Squad"
description: "A group that works together: whoever has the same name in it."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/squad.rs"
generated: true
---

# Squad

```rust
use ae_gem_ai::Squad;
```

A group that works together: whoever has the same name in it.

They tell each other whom they see, as far as they hear each other. Scripts ask with
[`Tactics`](tactics.md).

An entity that gets it also gets `Transform`.

## Fields

### voice

`f32`

How far they hear each other, in metres.

## Functions

### new

```rust
fn new(name: &str) -> Self
```

The squad with a name.

**Parameters**

- `name`: `&str`

**Returns** `Self`

### name

```rust
fn name(&self) -> &str
```

Its name.

**Returns** `&str`

## Traits

`Clone`, `Component`, `Debug`, `PartialEq`
