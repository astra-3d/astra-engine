---
title: "Line"
description: "A line of the timeline."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/timeline.rs"
generated: true
---

# Line

```rust
use ae_editor::Line;
```

A line of the timeline.

## Fields

### id

`String`

What it is, for no other line.

### name

`String`

What a person reads.

### icon

[`Option<(Icon, Color)>`](icon.md)

A picture in front of the name, with its colour.

### items

[`Vec<Item>`](item.md)

What is on it.

## Traits

`Clone`, `Debug`, `PartialEq`
