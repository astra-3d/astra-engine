---
title: "StatefulOne"
description: "The same as Stateful for scripts that run as a crowd, in crowd_update."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/state.rs"
generated: true
---

# StatefulOne

```rust
use astra_engine::prelude::*;
```

The same as [`Stateful`](stateful.md) for scripts that run as a crowd, in
[`crowd_update`](script.md#crowd_update).

## What it needs

### State

```rust
type State;
```

Its states, from [`states!`](index.md#states).

### states

```rust
fn states(&mut self) -> &mut States<Self::State>
```

The field that remembers in which state it is.

**Returns** [`&mut States<Self::State>`](states.md)

## What it has

| Name | What it does |
|---|---|
| [`enter`](#enter) | Once, when it comes into a state. |
| [`during`](#during) | In each run, for the state that it is in and before that for those around it. |
| [`leave`](#leave) | Once, when it leaves a state. |
| [`run_states`](#run_states) | Runs the states. |

### enter

```rust
fn enter(&mut self, state: Self::State, me: &mut One<'_>)
```

Once, when it comes into a state. For one inside of another, first the outer one
is entered.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut One<'_>`](one.md)

### during

```rust
fn during(&mut self, state: Self::State, me: &mut One<'_>) -> Option<Self::State>
```

In each run, for the state that it is in and before that for those around it.
Gives the state to go to, or nothing to stay.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut One<'_>`](one.md)

**Returns** `Option<Self::State>`

### leave

```rust
fn leave(&mut self, state: Self::State, me: &mut One<'_>)
```

Once, when it leaves a state. First the innermost one is left.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut One<'_>`](one.md)

### run_states

```rust
fn run_states(&mut self, me: &mut One<'_>)
```

Runs the states. Call it in every tick, and nothing of the others.

**Parameters**

- `me`: [`&mut One<'_>`](one.md)
