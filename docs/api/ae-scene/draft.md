---
title: "Draft"
description: "An object that somebody edits, for PartKind::looked_after."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# Draft

```rust
use astra_engine::scene::Draft;
```

An object that somebody edits, for [`PartKind::looked_after`](partkind.md#looked_after).

## Functions

### object

```rust
fn object(&self) -> &Object
```

The object as it is now.

**Returns** [`&Object`](object.md)

### read

```rust
fn read(&self, part: &str) -> Option<Settings<'_>>
```

What one of its parts is set to.

**Parameters**

- `part`: `&str`

**Returns** [`Option<Settings<'_>>`](settings.md)

### set

```rust
fn set(&mut self, part: &str, key: &str, value: Value) -> bool
```

Sets one of its parts. Says whether there is such a setting.

**Parameters**

- `part`: `&str`
- `key`: `&str`
- `value`: [`Value`](value.md)

**Returns** `bool`

## Traits

`Debug`
