---
title: "Minds"
description: "Asking and changing the Brain of an object, for Me."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Minds

```rust
use ae_gem_ai::Minds;
```

Asking and changing the [`Brain`](brain.md) of an object, for [`Me`](../ae-script/me.md).

```rust
use ae_gem_ai::mind::Minds;
use astra_engine::prelude::*;

/// Something hurts.
pub struct Damage(pub f32);

script! {
    /// Tells its behaviour what happens to its body.
    struct Body {}
}

impl Script for Body {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me, damage: &Damage| {
            me.add_value("life", -damage.0);
            me.fire("hurt");
        });
    }
}
```

## What it needs

| Name | What it does |
|---|---|
| [`state`](#state) | The innermost state of its behaviour. |
| [`is_in_state`](#is_in_state) | Whether its behaviour is in a state, or in one inside of it. |
| [`go_to_state`](#go_to_state) | Sends it to a state, wherever it is. |
| [`value`](#value) | A number that its behaviour remembers. |
| [`set_value`](#set_value) | Changes a value: a number, an object, a place, or something that is so or not. |
| [`add_value`](#add_value) | Adds to a number. |
| [`fire`](#fire) | Tells its behaviour that something has happened. |

### state

```rust
fn state(&self) -> Option<&str>
```

The innermost state of its behaviour.

**Returns** `Option<&str>`

### is_in_state

```rust
fn is_in_state(&self, state: &str) -> bool
```

Whether its behaviour is in a state, or in one inside of it.

**Parameters**

- `state`: `&str`

**Returns** `bool`

### go_to_state

```rust
fn go_to_state(&mut self, state: &str) -> bool
```

Sends it to a state, wherever it is. False if there is none.

**Parameters**

- `state`: `&str`

**Returns** `bool`

### value

```rust
fn value(&self, name: &str) -> f32
```

A number that its behaviour remembers. 0 if there is none.

**Parameters**

- `name`: `&str`

**Returns** `f32`

### set_value

```rust
fn set_value(&mut self, name: &str, to: impl Into<Thing>) -> bool
```

Changes a value: a number, an object, a place, or something that is so or not. False if
there is none with this name.

**Parameters**

- `name`: `&str`
- `to`: [`impl Into<Thing>`](thing.md)

**Returns** `bool`

### add_value

```rust
fn add_value(&mut self, name: &str, more: f32) -> bool
```

Adds to a number. False if there is none with this name.

**Parameters**

- `name`: `&str`
- `more`: `f32`

**Returns** `bool`

### fire

```rust
fn fire(&mut self, event: &str) -> bool
```

Tells its behaviour that something has happened. False if no way waits for that.

**Parameters**

- `event`: `&str`

**Returns** `bool`
