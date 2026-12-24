---
title: "Edited"
description: "The object whose script is set up in the editor, for Script::on_edit."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/edit.rs"
generated: true
---

# Edited

```rust
use astra_engine::prelude::*;
```

The object whose script is set up in the editor, for [`Script::on_edit`](script.md#on_edit).

## Functions

| Name | What it does |
|---|---|
| [`name`](#name) | Its name. |
| [`has`](#has) | Whether it has a part, such as `"light"`. |
| [`setting`](#setting) | What one of its parts is set to. |
| [`set`](#set) | Sets one of its parts, as the inspector does. |

### name

```rust
fn name(&self) -> &str
```

Its name.

**Returns** `&str`

### has

```rust
fn has(&self, part: &str) -> bool
```

Whether it has a part, such as `"light"`.

**Parameters**

- `part`: `&str`

**Returns** `bool`

### setting

```rust
fn setting<F: Field>(&self, part: &str, key: &str) -> Option<F>
```

What one of its parts is set to. Nothing if there is no such part or setting, or if it is
of another type.

**Parameters**

- `part`: `&str`
- `key`: `&str`

**Returns** `Option<F>`

### set

```rust
fn set(&mut self, part: &str, key: &str, value: impl Into<Value>) -> bool
```

Sets one of its parts, as the inspector does. Says whether there is such a setting.

**Parameters**

- `part`: `&str`
- `key`: `&str`
- `value`: [`impl Into<Value>`](../ae-scene/value.md)

**Returns** `bool`
