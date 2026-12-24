---
title: "Pull"
description: "A handle that is pulled."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/pull.rs"
generated: true
---

# Pull

```rust
use ae_editor::Pull;
```

A handle that is pulled.

## Fields

### grip

[`Grip`](grip.md)

Which one.

## Functions

### go

```rust
fn go(&mut self, p: Point, in_steps: bool) -> Pulled
```

The pointer has gone to a place. Says what has changed since the beginning.

**Parameters**

- `p`: `Point`
- `in_steps`: `bool`

**Returns** [`Pulled`](pulled.md)

## Traits

`Clone`, `Debug`
