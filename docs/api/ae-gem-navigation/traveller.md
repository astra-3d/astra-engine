---
title: "Traveller"
description: "What somebody can do on the way."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/mark.rs"
generated: true
---

# Traveller

```rust
use ae_gem_navigation::Traveller;
```

What somebody can do on the way. Without it, everything.

## Fields

### jumps

`bool`

It takes passages for a [`How::Jump`](how.md#jump) and a [`How::Drop`](how.md#drop).

### climbs

`bool`

It climbs.

### opens

`bool`

It can open doors.

### rides

`bool`

It takes lifts.

### is_careful

`bool`

It goes around an [`Area`](area.md) that costs more. Nobody goes into a closed one.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`
