---
title: "Asked"
description: "Said to the scripts of an object whose behaviour asks them to do something, in every tick until one of them answers that it is over."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/tasks.rs"
generated: true
---

# Asked

```rust
use ae_gem_ai::Asked;
```

Said to the scripts of an object whose behaviour asks them to do something, in every tick
until one of them [answers](asked.md#answer) that it is over.

```rust
use ae_gem_ai::Does;
use ae_gem_ai::mind::Asked;
use astra_engine::prelude::*;

script! {
    /// Strikes when its behaviour says so.
    struct Fist {}
}

impl Script for Fist {
    fn start(&mut self, me: &mut Me) {
        me.listen(|_: &mut Self, me, asked: &Asked| {
            if asked.is("strike") {
                log::info!("{} strikes", me.name());
                asked.answer(me, Does::Done);
            }
        });
    }
}
```

## Fields

### what

`String`

What it is asked for.

### number

`f32`

The number that the behaviour gives along, such as how strong.

### object

`Option<Entity>`

The object that the behaviour gives along.

### is_first

`bool`

Whether this is the first time.

## Functions

### is

```rust
fn is(&self, what: &str) -> bool
```

Whether it is asked for this.

**Parameters**

- `what`: `&str`

**Returns** `bool`

### answer

```rust
fn answer(&self, me: &mut Me<'_>, does: Does)
```

Says how it goes. As long as nobody does, it is asked again.

**Parameters**

- `me`: [`&mut Me<'_>`](../ae-script/me.md)
- `does`: [`Does`](does.md)

## Traits

`Clone`, `Debug`, `PartialEq`
