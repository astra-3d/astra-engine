---
title: "Sheet"
description: "What a timeline shows and what is chosen on it."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/timeline.rs"
generated: true
---

# Sheet

```rust
use ae_editor::Sheet;
```

What a timeline shows and what is chosen on it. Copies are the same one.

## Fields

### time

`Signal<f32>`

The time that is shown.

### chosen

[`Signal<BTreeSet<Mark>>`](index.md#mark)

The items that are chosen.

### line

`Signal<Option<String>>`

The line that is chosen.

## Functions

### reset

```rust
fn reset(self)
```

Shows everything again, from the beginning, with nothing chosen.

### element

```rust
fn element(
    self,
    name: &'static str,
    seconds: impl Fn() -> f32 + 'static,
    lines: impl Fn() -> Vec<Line> + 'static,
    act: impl Fn(Act) + 'static,
) -> Element
```

The timeline. `seconds` is how long the whole is; `act` does what somebody wants.

**Parameters**

- `name`: `&'static str`
- `seconds`: `impl Fn() -> f32 + 'static`
- `lines`: [`impl Fn() -> Vec<Line> + 'static`](line.md)
- `act`: [`impl Fn(Act) + 'static`](act.md)

**Returns** `Element`

## Traits

`Clone`, `Copy`, `Default`
