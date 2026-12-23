---
title: "Preset"
description: "Values that fit a type of game."
kind: "struct"
package: "ae-gem-replication"
source: "gems/replication/shared/src/preset.rs"
generated: true
---

# Preset

```rust
use ae_gem_replication::Preset;
```

Values that fit a type of game. They are only a beginning: change any of them, or make
your own. The engine does not remember which one it was.

```rust
use ae_gem_replication::{Preset, Presets};
use astra_engine::prelude::*;

let mut app = App::new();
app.preset(Preset {
    bytes_per_second: 48 * 1024,
    ..Preset::shooter()
});
```

## Fields

### tick_rate

[`TickRate`](../ae-core/tickrate.md)

Steps of the simulation per second. Server and clients need the same.

### bytes_per_second

`u32`

See [`ServerSettings::bytes_per_second`](serversettings.md#bytes_per_second).

### focus

`f32`

See [`ServerSettings::focus`](serversettings.md#focus).

## Functions

### strategy

```rust
const fn strategy() -> Self
```

Thousands of units seen from above. What is at the edge of the picture matters nearly
as much as its middle.

**Returns** `Self`

### mmorpg

```rust
const fn mmorpg() -> Self
```

One character for each player, and crowds. What is close matters most.

**Returns** `Self`

### shooter

```rust
const fn shooter() -> Self
```

Around a hundred players who aim at each other, some from far away. Everything is as
new as it can be, for more bytes and more work per player.

**Returns** `Self`

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
