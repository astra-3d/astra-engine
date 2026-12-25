---
title: "Ahead"
description: "Something that a part needs and that takes long, such as the file of a model, for PartKind::read_ahead."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/coming.rs"
generated: true
---

# Ahead

```rust
use astra_engine::scene::Ahead;
```

Something that a part needs and that takes long, such as the file of a model, for
[`PartKind::read_ahead`](partkind.md#read_ahead).

## Fields

### key

`String`

What it is. The same one is read once, however many parts need it.

### read

[`Box<dyn FnOnce() -> Arrive + Send>`](index.md#arrive)

Reads it, in another thread.

## Traits

`Debug`
