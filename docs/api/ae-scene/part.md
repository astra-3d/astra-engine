---
title: "Part"
description: "Something that an object is or does, such as a shape or a light."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# Part

```rust
use astra_engine_client::scene::Part;
```

Something that an object is or does, such as a shape or a light.

## Fields

### kind

`String`

The key of its [`PartKind`](partkind.md).

### off

`bool`

Turned off, it is as if it were not there.

### settings

[`BTreeMap<String, Value>`](value.md)

What is set to something else than its default.

## Functions

### new

```rust
fn new(kind: &str) -> Self
```

A part of a kind, with nothing set.

**Parameters**

- `kind`: `&str`

**Returns** `Self`

### with

```rust
fn with(self, key: &str, value: Value) -> Self
```

The same part with something set.

**Parameters**

- `key`: `&str`
- `value`: [`Value`](value.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
