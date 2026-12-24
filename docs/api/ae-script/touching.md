---
title: "Touching"
description: "Everything that touches now."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Touching

```rust
use astra_engine::script::Touching;
```

Everything that touches now. Whoever fills [`Meetings`](meetings.md) keeps it.

## Functions

### go_on

```rust
fn go_on(&mut self)
```

Begins a tick: what began in the last one is no longer new.

### begin

```rust
fn begin(&mut self, parts: [Entity; 2], wholes: [Entity; 2], is_trigger: bool)
```

Two colliders begin to touch. `wholes` are the objects to which they belong.

**Parameters**

- `parts`: `[Entity; 2]`
- `wholes`: `[Entity; 2]`
- `is_trigger`: `bool`

### end

```rust
fn end(&mut self, [a, b]: [Entity; 2]) -> Option<[Entity; 2]>
```

Two colliders no longer touch. Gives the objects to which they belonged, which may not be
known any more in another way.

**Parameters**

- `[a, b]`: `[Entity; 2]`

**Returns** `Option<[Entity; 2]>`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
