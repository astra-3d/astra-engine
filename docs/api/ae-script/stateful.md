---
title: "Stateful"
description: "A script with states, such as a guard who patrols, fights or flees."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/state.rs"
generated: true
---

# Stateful

```rust
use astra_engine::prelude::*;
```

A script with states, such as a guard who patrols, fights or flees.

```rust
use ae_script::{Me, Script, Stateful, States, script, states};

states! {
    pub enum Light {
        Red,
        Green { Steady, Blinks },
    }
}

script! {
    /// Tells others when they may walk.
    pub struct Crossing {
        light: States<Light>,
    }
}

impl Stateful for Crossing {
    type State = Light;

    fn states(&mut self) -> &mut States<Light> {
        &mut self.light
    }

    fn enter(&mut self, state: Light, me: &mut Me) {
        if state == Light::Green {
            me.show();
        }
    }

    fn during(&mut self, state: Light, me: &mut Me) -> Option<Light> {
        let seconds = self.light.seconds_in(state);
        match state {
            Light::Red if seconds > 10.0 => Some(Light::Green),
            Light::Green if seconds > 8.0 => Some(Light::Red),
            Light::Steady if seconds > 6.0 => Some(Light::Blinks),
            _ => None,
        }
    }

    fn leave(&mut self, state: Light, me: &mut Me) {
        if state == Light::Green {
            me.hide();
        }
    }
}

impl Script for Crossing {
    fn fixed_update(&mut self, me: &mut Me) {
        self.run_states(me);
    }
}
```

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
fn enter(&mut self, state: Self::State, me: &mut Me<'_>)
```

Once, when it comes into a state. For one inside of another, first the outer one
is entered.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut Me<'_>`](me.md)

### during

```rust
fn during(&mut self, state: Self::State, me: &mut Me<'_>) -> Option<Self::State>
```

In each run, for the state that it is in and before that for those around it.
Gives the state to go to, or nothing to stay.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut Me<'_>`](me.md)

**Returns** `Option<Self::State>`

### leave

```rust
fn leave(&mut self, state: Self::State, me: &mut Me<'_>)
```

Once, when it leaves a state. First the innermost one is left.

**Parameters**

- `state`: `Self::State`
- `me`: [`&mut Me<'_>`](me.md)

### run_states

```rust
fn run_states(&mut self, me: &mut Me<'_>)
```

Runs the states. Call it in every tick, and nothing of the others.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
