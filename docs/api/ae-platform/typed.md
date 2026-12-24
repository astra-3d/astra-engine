---
title: "Typed"
description: "Something that was typed, for fields with text."
kind: "enum"
package: "ae-platform"
source: "crates/ae-platform/src/input.rs"
generated: true
---

# Typed

```rust
use astra_engine_client::platform::Typed;
```

Something that was typed, for fields with text. Unlike keys, it depends on the layout of the
keyboard, and it repeats while a key is held.

## Variants

### Text

Letters.

- `String`

### Composing

Letters that are not final yet, as when writing Japanese, and where the caret is in them.

- `String`
- `Option<usize>`

### Key

A key without a letter, such as an arrow key.

- `key`: `KeyCode`. Which one
- `shift`: `bool`. Whether Shift is held, which selects
- `stride`: [`Stride`](stride.md). How far it goes with the other keys that are held

### Shortcut

A letter with Control, or with Command on a Mac, such as `'c'` to copy. The other value is
whether Shift is held.

- `char`
- `bool`

## Traits

`Clone`, `Debug`, `Eq`, `PartialEq`
