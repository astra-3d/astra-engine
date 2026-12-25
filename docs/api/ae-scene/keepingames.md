---
title: "KeepInGames"
description: "Puts more into saved games than objects, such as land that was dug up."
kind: "trait"
package: "ae-scene"
source: "crates/ae-scene/src/session.rs"
generated: true
---

# KeepInGames

```rust
use astra_engine::scene::KeepInGames;
```

Puts more into saved games than objects, such as land that was dug up. For gems.

## What it needs

### keep_in_games

```rust
fn keep_in_games(
    &mut self,
    name: &'static str,
    save: fn(&mut World) -> Value,
    load: fn(&mut World, &Value),
) -> &mut Self
```

Adds something under a name. `save` gives it when a game is saved, and `load` gets it back
after the scene is there and before scripts start. It is not called for games that were
saved without it.

**Parameters**

- `name`: `&'static str`
- `save`: `fn(&mut World) -> Value`
- `load`: `fn(&mut World, &Value)`

**Returns** `&mut Self`
