---
title: "States"
description: "Which state it is in."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/state.rs"
generated: true
---

# States

```rust
use astra_engine::prelude::*;
```

Which state it is in. A field of a script, without a value. See [`Stateful`](stateful.md).

## Functions

| Name | What it does |
|---|---|
| [`now`](#now) | The state that it is in, the innermost one. |
| [`is_in`](#is_in) | Whether it is in a state, or in one that is inside of it. |
| [`before`](#before) | The state that it was in before this one. |
| [`seconds`](#seconds) | For how many seconds it has been in this state, the innermost one. |
| [`seconds_in`](#seconds_in) | For how many seconds it has been in a state or in those inside of it. |
| [`go`](#go) | Goes to another state when the states run the next time. |

### now

```rust
fn now(&self) -> S
```

The state that it is in, the innermost one.

**Returns** `S`

### is_in

```rust
fn is_in(&self, state: S) -> bool
```

Whether it is in a state, or in one that is inside of it.

**Parameters**

- `state`: `S`

**Returns** `bool`

### before

```rust
fn before(&self) -> Option<S>
```

The state that it was in before this one.

**Returns** `Option<S>`

### seconds

```rust
fn seconds(&self) -> f32
```

For how many seconds it has been in this state, the innermost one.

**Returns** `f32`

### seconds_in

```rust
fn seconds_in(&self, state: S) -> f32
```

For how many seconds it has been in a state or in those inside of it. 0 if it is not.

**Parameters**

- `state`: `S`

**Returns** `f32`

### go

```rust
fn go(&mut self, state: S)
```

Goes to another state when the states run the next time. For what happens from outside,
such as a hit. The last one counts. Nothing happens if it is in there already.

**Parameters**

- `state`: `S`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `Serialize`
