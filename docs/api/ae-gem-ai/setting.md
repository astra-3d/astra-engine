---
title: "Setting"
description: "Something that a kind of task can be set to."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Setting

```rust
use ae_gem_ai::Setting;
```

Something that a kind of task can be set to.

## Fields

### key

`&'static str`

Its name in files. Changing it breaks them.

### name

`&'static str`

Its name for people.

### about

`&'static str`

What it does, in a sentence.

### takes

[`Takes`](takes.md)

What it takes.

## Functions

### new

```rust
const fn new(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    takes: Takes,
) -> Self
```

A setting of any kind.

**Parameters**

- `key`: `&'static str`
- `name`: `&'static str`
- `about`: `&'static str`
- `takes`: [`Takes`](takes.md)

**Returns** `Self`

### number

```rust
const fn number(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    usual: f32,
    range: (f32, f32),
    unit: &'static str,
) -> Self
```

A number.

**Parameters**

- `key`: `&'static str`
- `name`: `&'static str`
- `about`: `&'static str`
- `usual`: `f32`
- `range`: `(f32, f32)`
- `unit`: `&'static str`

**Returns** `Self`

### target

```rust
const fn target(
    key: &'static str,
    name: &'static str,
    about: &'static str,
    usual: &'static str,
) -> Self
```

An object or a place.

**Parameters**

- `key`: `&'static str`
- `name`: `&'static str`
- `about`: `&'static str`
- `usual`: `&'static str`

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
