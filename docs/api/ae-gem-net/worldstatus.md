---
title: "WorldStatus"
description: "A world, as one sees it from outside."
kind: "struct"
package: "ae-gem-net"
source: "gems/net/shared/src/worlds.rs"
generated: true
---

# WorldStatus

```rust
use ae_gem_net::WorldStatus;
```

A world, as one sees it from outside.

## Fields

### id

[`WorldId`](worldid.md)

Its name.

### kind

`&'static str`

What it was opened as.

### players

`usize`

Players in it, with those whose place is kept.

### places

`usize`

The most players that it takes.

## Functions

### is_full

```rust
fn is_full(&self) -> bool
```

Nobody else can enter.

**Returns** `bool`

## Traits

`Clone`, `Copy`, `Debug`, `Eq`, `PartialEq`
