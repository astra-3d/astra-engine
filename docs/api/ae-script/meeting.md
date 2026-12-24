---
title: "Meeting"
description: "Something that scripts on an object are told."
kind: "enum"
package: "ae-script"
source: "crates/ae-script/src/touch.rs"
generated: true
---

# Meeting

```rust
use astra_engine::script::Meeting;
```

Something that scripts on an object are told.

## Variants

### Hit

It touches something solid.

- [`Collision`](collision.md)

### Left

It no longer does.

- `Entity`

### Entered

Something came into a trigger.

- `Entity`

### Exited

Something left a trigger.

- `Entity`

### Broke

What held it to something else broke.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
