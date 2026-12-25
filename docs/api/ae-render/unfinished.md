---
title: "Unfinished"
description: "Who still loads something for the picture."
kind: "resource"
package: "ae-render"
source: "crates/ae-render/src/scene/others.rs"
generated: true
---

# Unfinished

```rust
use astra_engine_client::render::Unfinished;
```

Who still loads something for the picture. Programs that do not draw all the time, such as the
editor, go on until nobody is left.

## Functions

### set

```rust
fn set(&mut self, who: &'static str, is_unfinished: bool)
```

Says whether a gem still loads.

**Parameters**

- `who`: `&'static str`
- `is_unfinished`: `bool`

### is_empty

```rust
fn is_empty(&self) -> bool
```

Whether everything is there.

**Returns** `bool`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Eq`, `PartialEq`, `Resource`
