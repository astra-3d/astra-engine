---
title: "Item"
description: "Something on a Line."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/timeline.rs"
generated: true
---

# Item

```rust
use ae_editor::Item;
```

Something on a [`Line`](line.md).

## Fields

### id

`u32`

Its number, that no other one of the line has.

### at

`f32`

When it is, in seconds.

### long

`f32`

How long it is. A key has 0, and everything else is a block.

### name

`String`

What is written on a block.

### ink

`Color`

The colour.

### form

[`Form`](form.md)

How a key looks.

## Traits

`Clone`, `Debug`, `PartialEq`
