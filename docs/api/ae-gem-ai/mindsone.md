---
title: "MindsOne"
description: "The part of Minds that there is for One of a crowd."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# MindsOne

```rust
use ae_gem_ai::MindsOne;
```

The part of [`Minds`](minds.md) that there is for [`One`](../ae-script/one.md) of a crowd.

## What it needs

| Name | What it does |
|---|---|
| [`state`](#state) | The innermost state of its behaviour. |
| [`is_in_state`](#is_in_state) | Whether its behaviour is in a state, or in one inside of it. |
| [`value`](#value) | A number that its behaviour remembers. |
| [`set_value`](#set_value) | Changes a value, after all of the crowd have run. |
| [`add_value`](#add_value) | Adds to a number, after all of the crowd have run. |
| [`fire`](#fire) | Tells its behaviour that something has happened, after all of the crowd have run. |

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
fn set_value(&mut self, name: &'static str, to: impl Into<Thing>)
```

Changes a value, after all of the crowd have run.

**Parameters**

- `name`: `&'static str`
- `to`: [`impl Into<Thing>`](thing.md)

### add_value

```rust
fn add_value(&mut self, name: &'static str, more: f32)
```

Adds to a number, after all of the crowd have run.

**Parameters**

- `name`: `&'static str`
- `more`: `f32`

### fire

```rust
fn fire(&mut self, event: &'static str)
```

Tells its behaviour that something has happened, after all of the crowd have run.

**Parameters**

- `event`: `&'static str`
