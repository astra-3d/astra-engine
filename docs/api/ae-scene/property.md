---
title: "Property"
description: "Something that a part can be set to."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# Property

```rust
use astra_engine_client::scene::Property;
```

Something that a part can be set to.

## Fields

### key

`&'static str`

Its name in files. Changing it breaks them.

### label

`&'static str`

Its name for people.

### about

`&'static str`

What it does, in a sentence.

### holds

[`Holds`](holds.md)

What it holds.

### only

`Option<(&'static str, &'static [&'static str])>`

Only of use while a choice, named by its key, is one of these.

## Functions

### new

```rust
const fn new(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    holds: Holds,
) -> Self
```

A property that is always of use.

**Parameters**

- `key`: `&'static str`
- `label`: `&'static str`
- `about`: `&'static str`
- `holds`: [`Holds`](holds.md)

**Returns** `Self`

### only

```rust
const fn only(self, key: &'static str, names: &'static [&'static str]) -> Self
```

Only of use while the choice `key` is one of `names`.

**Parameters**

- `key`: `&'static str`
- `names`: `&'static [&'static str]`

**Returns** `Self`

### number

```rust
const fn number(
    key: &'static str,
    label: &'static str,
    about: &'static str,
    default: f32,
    range: (f32, f32),
    unit: &'static str,
) -> Self
```

A number.

**Parameters**

- `key`: `&'static str`
- `label`: `&'static str`
- `about`: `&'static str`
- `default`: `f32`
- `range`: `(f32, f32)`
- `unit`: `&'static str`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
