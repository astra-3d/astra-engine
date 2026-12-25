---
title: "Writer"
description: "Saves one thing after the other in a thread, so that two never write the same file."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/keeper.rs"
generated: true
---

# Writer

```rust
use ae_editor::Writer;
```

Saves one thing after the other in a thread, so that two never write the same file. It is done
with all of them before it goes away.

## Functions

### new

```rust
fn new(save: fn(&T) -> Result<()>) -> Self
```

`save` writes what has changed in something. It is often called when nothing has.

**Parameters**

- `save`: `fn(&T) -> Result<()>`

**Returns** `Self`

### save

```rust
fn save(&self, thing: T)
```

Saves what has changed, soon.

**Parameters**

- `thing`: `T`

### trouble

```rust
fn trouble(&self) -> Option<String>
```

Why something could not be saved, once.

**Returns** `Option<String>`

## Traits

`Drop`
