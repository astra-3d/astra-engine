---
title: "Leaving"
description: "A Player with this goes to another world at the end of this tick."
kind: "component"
package: "ae-gem-replication"
source: "gems/replication/shared/src/luggage.rs"
generated: true
---

# Leaving

```rust
use ae_gem_replication::Leaving;
```

A [`Player`](player.md) with this goes to another world at the end of this tick. The
last moment to write into its components what should go along, such as the health of its
character, and to clear away what stays behind: when the other world has closed, the player
is back in the next tick. Over a border nobody gets this, because the character comes along.

## Traits

`Clone`, `Component`, `Copy`, `Debug`
