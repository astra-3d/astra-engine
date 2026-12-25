---
title: "Takes"
description: "What a Setting takes, with what it is if nothing is set."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Takes

```rust
use ae_gem_ai::Takes;
```

What a [`Setting`](setting.md) takes, with what it is if nothing is set.

## Variants

### Switch

On or off.

- `bool`

### Number

A number, or the name of a value.

- `usual`: `f32`. What it is if nothing is set
- `range`: `(f32, f32)`. The least and the greatest
- `unit`: `&'static str`. Such as `m`, or nothing

### Vector

Three numbers, such as a way.

- `[f32; 3]`

### Text

Any text.

- `&'static str`

### Choice

One of several names. The first one is the usual one.

- `&'static [&'static str]`

### File

The path of a file in the project, with one of these endings.

- `&'static [&'static str]`

### Target

An object or a place, by the name of a value or a [`Fact`](fact.md).

- `&'static str`

### Value

The name of a value of the behaviour, which the task changes.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
