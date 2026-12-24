---
title: "Wanted"
description: "Said to a door or a lift by somebody who comes, once in a second as long as it waits."
kind: "struct"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/mark.rs"
generated: true
---

# Wanted

```rust
use ae_gem_navigation::Wanted;
```

Said to a door or a lift by somebody who comes, once in a second as long as it waits.

A lift should come to [`place`](wanted.md#place), which is a floor and not where its own middle
has to be.

## Fields

### who

`Entity`

Who waits.

### place

[`Position`](../ae-world/position.md)

Where a lift should go now: to whoever waits, or to where they get off. For a door it is
the other side.

## Traits

`Clone`, `Copy`, `Debug`, `PartialEq`
