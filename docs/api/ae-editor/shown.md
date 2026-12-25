---
title: "Shown"
description: "What a screenshot shows."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/lib.rs"
generated: true
---

# Shown

```rust
use ae_editor::Shown;
```

What a [`screenshot`](index.md#screenshot) shows.

## Fields

### scene

`Option<PathBuf>`

The scene, or a new one.

### selected

`Option<String>`

The object that is selected, by its name.

### layout

`Option<String>`

The arrangement of the panels, or the first one.

### panels

`Vec<String>`

Panels that are in front.

### clicks

`Vec<String>`

Controls and entries of menus that are clicked one after the other, by their names.
`type:light` types something instead, `wait:10` draws as many pictures, and
`drag:Lamp:40,-10` drags something by as many pixels to the right and down.
`hold:Lamp:40,-10` does the same and does not let go.

### ticks

`Option<u32>`

How many ticks the game has run, if it is played.

## Traits

`Clone`, `Debug`, `Default`
