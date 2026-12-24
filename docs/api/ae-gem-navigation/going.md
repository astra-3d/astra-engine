---
title: "Going"
description: "How a Trip goes on."
kind: "enum"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Going

```rust
use ae_gem_navigation::Going;
```

How a [`Trip`](trip.md) goes on.

## Variants

### Looking

It still looks for a way.

### Walking

It walks.

### There

It is there. In a crowd, those around the first one are there too.

### NoWay

There is no way, as far as it can see. It looks again from time to time.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
