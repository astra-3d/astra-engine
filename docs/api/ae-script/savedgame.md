---
title: "SavedGame"
description: "A game that was saved, for a list to choose from."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/games.rs"
generated: true
---

# SavedGame

```rust
use astra_engine::prelude::*;
```

A game that was saved, for a list to choose from.

## Fields

### name

`String`

Under which name.

### about

`String`

What the game has said about it, such as "Chapter 3".

### scene

`String`

The path of its scene.

### seconds

`u64`

When it was saved, in seconds since 1970. [`when`](savedgame.md#when) is easier to use.

## Functions

### when

```rust
fn when(&self) -> SystemTime
```

When it was saved.

**Returns** `SystemTime`

## Traits

`Clone`, `Debug`, `Deserialize`, `Eq`, `PartialEq`, `Serialize`
