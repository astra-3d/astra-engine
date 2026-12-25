---
title: "Failing"
description: "What happens when a script fails, which is when it panics: with an unwrap of nothing, or a place in a list that there is not."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/failing.rs"
generated: true
---

# Failing

```rust
use astra_engine::prelude::*;
```

What happens when a script fails, which is when it panics: with an `unwrap` of nothing, or a
place in a list that there is not.

```rust
use ae_app::App;
use ae_script::Failing;

App::new().insert_resource(Failing::Rests);
```

Programs that are built with `panic = "abort"` always end.

## Variants

### Stops

The game ends, and the editor stops playing and says why. This finds mistakes, so it is the
default.

### Rests

Only this one script does nothing any more, with its timers and steps, and everything else
goes on. For finished games, as a door that does not open is better than a lost evening.
The console says it.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Resource`
