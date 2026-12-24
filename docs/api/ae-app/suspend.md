---
title: "Suspend"
description: "Runs when the game is held from outside and gets no frames for a while, as when somebody pauses it in the editor."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/app.rs"
generated: true
---

# Suspend

```rust
use astra_engine::app::Suspend;
```

Runs when the game is held from outside and gets no frames for a while, as when somebody
pauses it in the editor. For what goes on by itself otherwise, such as sound.

## Traits

`Clone`, `Debug`, `Eq`, `Hash`, `PartialEq`, `ScheduleLabel`
