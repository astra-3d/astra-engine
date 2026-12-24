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

What somebody can do on the way. Without it, everything that is marked with a [`Passage`](passage.md).

```rust
use ae_gem_navigation::Traveller;

// Jumps over gaps of 3 m and onto things of 1.2 m, and drops down 4 m, all without marks.
let nimble = Traveller { far: 3.0, high: 1.2, deep: 4.0, ..Traveller::default() };
```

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

### far

`f32`

How far it jumps where no [`Passage`](passage.md) is, in metres, up to 6: over gaps, low walls and onto
things. With 0 it needs marks. It has to be able to jump.

### high

`f32`

How much higher the ground can be to which it jumps, or what it jumps over, in metres.

### deep

`f32`

How deep it drops down where no passage is, in metres.

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `Default`, `PartialEq`
