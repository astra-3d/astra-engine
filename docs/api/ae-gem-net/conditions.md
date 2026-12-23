---
title: "Conditions"
description: "How bad a Rehearsal is."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/rehearsal.rs"
generated: true
---

# Conditions

```rust
use ae_gem_net::Conditions;
```

How bad a [`Rehearsal`](rehearsal.md) is.

## Fields

### delay

`u32`

Steps from one side to the other. It takes at least one, so 0 is the same as 1.

### jitter

`u32`

Up to so many more steps, by chance. Datagrams overtake each other.

### loss

`f32`

The part of all packets that gets lost, from 0 to 1. A message is sent again, so it
and those after it arrive later.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `PartialEq`
