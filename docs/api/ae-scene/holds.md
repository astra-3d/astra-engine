---
title: "Holds"
description: "What a property holds, with its default."
kind: "enum"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# Holds

```rust
use astra_engine_client::scene::Holds;
```

What a property holds, with its default.

## Variants

### Switch

On or off.

- `bool`

### Number

A number within a range.

- `default`: `f32`. What it is if nothing is set
- `range`: `(f32, f32)`. The least and the greatest
- `unit`: `&'static str`. Such as `m`, or nothing

### Whole

A number without digits after the point. Exact up to 16 million.

- `default`: `i32`. What it is if nothing is set
- `range`: `(i32, i32)`. The least and the greatest

### Vector

Three numbers, such as a direction or a size.

- `[f32; 3]`

### Color

Red, green and blue from 0 to 1, as people write colours.

- `[f32; 3]`

### Choice

One of several names. The first is the default.

- `&'static [&'static str]`

### File

The path of a file in the project, with one of these endings.

- `&'static [&'static str]`

### Object

Another object of the scene, or none.

### Text

Any text, with its default.

- `&'static str`

### List

Any number of the same.

- `of`: [`&'static [Property]`](property.md). What each of them is: one property with the key [`Settings::ITEM`](settings.md#item)
- `default`: [`&'static [Value]`](value.md). Those that are there if nothing is set

### Group

Several properties together.

- [`&'static [Property]`](property.md)

## Functions

### default_value

```rust
fn default_value(&self) -> Value
```

What it is if nothing is set, as a value.

**Returns** [`Value`](value.md)

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
