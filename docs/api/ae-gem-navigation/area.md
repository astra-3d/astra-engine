---
title: "Area"
description: "A box in which one goes less gladly, or not at all: mud, fire, a street, a camp of enemies."
kind: "component"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/mark.rs"
generated: true
---

# Area

```rust
use ae_gem_navigation::Area;
```

A box in which one goes less gladly, or not at all: mud, fire, a street, a camp of enemies.

Only move it now and then, as the ground in it is measured again each time.

An entity that gets it also gets `Transform`.

## Fields

### size

`Vec3`

Its size. The feet have to be in it.

### cost

`f32`

How much longer a metre in it seems: with 3, one goes up to three times as far around it.

### is_closed

`bool`

Nobody goes in. Whoever is in it leaves.

## Functions

### slow

```rust
fn slow(size: Vec3, cost: f32) -> Self
```

One in which every metre seems longer.

**Parameters**

- `size`: `Vec3`
- `cost`: `f32`

**Returns** `Self`

### closed

```rust
fn closed(size: Vec3) -> Self
```

One that nobody enters.

**Parameters**

- `size`: `Vec3`

**Returns** `Self`

## Traits

`Clone`, `Component`, `Copy`, `Debug`, `PartialEq`
