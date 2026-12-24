---
title: "Value"
description: "What a part can be set to."
kind: "enum"
package: "ae-scene"
source: "crates/ae-scene/src/file.rs"
generated: true
---

# Value

```rust
use astra_engine_client::scene::Value;
```

What a part can be set to.

## Variants

### Switch

On or off.

- `bool`

### Number

A number.

- `f32`

### Vector

Three numbers: a direction, or red, green and blue as people write colours.

- `[f32; 3]`

### Text

The name of a choice, a text, or the path of a file in the project.

- `String`

### Object

Another object of the scene.

- `object`: [`ObjectId`](objectid.md). Which one

### List

Any number of values of one kind.

- `list`: [`Vec<Value>`](value.md). In their order

### Group

Several values with names.

- `group`: [`BTreeMap<String, Value>`](value.md). By their keys

## Traits

`Clone`, `Debug`, `Deserialize`, `From`, `PartialEq`, `Serialize`
