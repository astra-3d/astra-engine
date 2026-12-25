---
title: "Fact"
description: "Something that every behaviour can ask by its name, such as how far away the enemy is."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Fact

```rust
use ae_gem_ai::Fact;
```

Something that every behaviour can ask by its name, such as how far away the enemy is.

```rust
use ae_gem_ai::mind::{AddMind, Fact};
use astra_engine::prelude::*;

let mut app = App::new();
app.add_fact(Fact::number("height", "How high it is, in metres.", |me| me.position().y));
```

## Fields

### name

`&'static str`

Its name in files and for people. Changing it breaks files.

### about

`&'static str`

What it is, in a sentence.

### is_target

`bool`

It is an object or a place, and not a number.

## Functions

### number

```rust
fn number(
    name: &'static str,
    about: &'static str,
    ask: impl Fn(&mut One<'_>) -> f32 + Send + Sync + 'static,
) -> Self
```

A number.

**Parameters**

- `name`: `&'static str`
- `about`: `&'static str`
- `ask`: [`impl Fn(&mut One<'_>) -> f32 + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

### switch

```rust
fn switch(
    name: &'static str,
    about: &'static str,
    ask: impl Fn(&mut One<'_>) -> bool + Send + Sync + 'static,
) -> Self
```

Something that is so or not.

**Parameters**

- `name`: `&'static str`
- `about`: `&'static str`
- `ask`: [`impl Fn(&mut One<'_>) -> bool + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

### target

```rust
fn target<T: Into<Thing>>(
    name: &'static str,
    about: &'static str,
    ask: impl Fn(&mut One<'_>) -> T + Send + Sync + 'static,
) -> Self
```

An object or a place, or nothing.

**Parameters**

- `name`: `&'static str`
- `about`: `&'static str`
- `ask`: [`impl Fn(&mut One<'_>) -> T + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`
