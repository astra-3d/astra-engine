---
title: "Act"
description: "What somebody does on the timeline."
kind: "enum"
package: "ae-editor"
source: "crates/ae-editor/src/timeline.rs"
generated: true
---

# Act

```rust
use ae_editor::Act;
```

What somebody does on the timeline.

## Variants

### Seek

Goes to a time.

- `f32`

### Grab

Takes hold of the chosen items, before they are shifted or stretched.

### Shift

Moves them by so many seconds from where they were when they were grabbed.

- `f32`

### Stretch

Moves the end of a block, or its beginning if it is true, to a time.

- [`Mark`](index.md#mark)
- `bool`
- `f32`

### Drop

Lets go of them.

### Remove

Takes the chosen items away.

### Copy

Remembers the chosen items.

### Paste

Puts what is remembered to the time that is shown.

### Add

Wants something new on a line, at a time.

- `String`
- `f32`

### Play

Plays, or stops doing so.

## Traits

`Clone`, `Debug`, `PartialEq`
