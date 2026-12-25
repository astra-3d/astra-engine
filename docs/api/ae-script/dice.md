---
title: "Dice"
description: "Where chance comes from."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/dice.rs"
generated: true
---

# Dice

```rust
use astra_engine::prelude::*;
```

Where chance comes from. [`Me::dice`](me.md#dice) has one for the whole game. A `Dice` of its own always
goes the same way from the same seed, whatever else happens: for a level that is made anew
from its number. Not for secrets.

```rust
use ae_script::Dice;

let mut level = Dice::new(42);
let rooms = level.whole(5..=9);
assert_eq!(rooms, Dice::new(42).whole(5..=9));
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | One that goes the way of this seed. |
| [`split`](#split) | Another one that goes its own way from here. |
| [`number`](#number) | Any number in a range. |
| [`whole`](#whole) | Any whole number in a range, with both ends. |
| [`chance`](#chance) | Whether something happens that does so in this part of all cases, from 0 to 1. |
| [`pick`](#pick) | Any of several things. |
| [`pick_by`](#pick_by) | Any of several things, of which some come more often: one with a weight of 2 twice as often as one with 1. |
| [`shuffle`](#shuffle) | Brings things into any order, as one does with cards. |
| [`way`](#way) | Any direction, with a length of 1. |
| [`in_ball`](#in_ball) | Any place in a ball around 0, everywhere as likely. |
| [`in_circle`](#in_circle) | Any place on level ground in a circle around 0, everywhere as likely. |
| [`part`](#part) | Any number from 0 up to, but not, 1. |
| [`roll`](#roll) | Any number of 64 bits. |

### new

```rust
fn new(seed: u64) -> Self
```

One that goes the way of this seed.

**Parameters**

- `seed`: `u64`

**Returns** `Self`

### split

```rust
fn split(&mut self) -> Self
```

Another one that goes its own way from here. What it is used for does not change what
this one does next.

**Returns** `Self`

### number

```rust
fn number(&mut self, range: RangeInclusive<f32>) -> f32
```

Any number in a range.

**Parameters**

- `range`: `RangeInclusive<f32>`

**Returns** `f32`

### whole

```rust
fn whole(&mut self, range: RangeInclusive<i32>) -> i32
```

Any whole number in a range, with both ends.

**Parameters**

- `range`: `RangeInclusive<i32>`

**Returns** `i32`

### chance

```rust
fn chance(&mut self, part: f32) -> bool
```

Whether something happens that does so in this part of all cases, from 0 to 1.

**Parameters**

- `part`: `f32`

**Returns** `bool`

### pick

```rust
fn pick<'a, T>(&mut self, all: &'a [T]) -> Option<&'a T>
```

Any of several things. Nothing if there are none.

**Parameters**

- `all`: `&'a [T]`

**Returns** `Option<&'a T>`

### pick_by

```rust
fn pick_by<'a, T>(&mut self, all: &'a [T], weight: impl Fn(&T) -> f32) -> Option<&'a T>
```

Any of several things, of which some come more often: one with a weight of 2 twice as
often as one with 1. Nothing if no weight is above 0.

```rust
let loot = [("gold", 10.0), ("sword", 1.0), ("nothing", 0.0)];
let found = dice.pick_by(&loot, |(_, weight)| *weight).unwrap();
assert_ne!(found.0, "nothing");
```

**Parameters**

- `all`: `&'a [T]`
- `weight`: `impl Fn(&T) -> f32`

**Returns** `Option<&'a T>`

### shuffle

```rust
fn shuffle<T>(&mut self, all: &mut [T])
```

Brings things into any order, as one does with cards.

**Parameters**

- `all`: `&mut [T]`

### way

```rust
fn way(&mut self) -> Vec3
```

Any direction, with a length of 1.

**Returns** `Vec3`

### in_ball

```rust
fn in_ball(&mut self, radius: f32) -> Vec3
```

Any place in a ball around 0, everywhere as likely.

**Parameters**

- `radius`: `f32`

**Returns** `Vec3`

### in_circle

```rust
fn in_circle(&mut self, radius: f32) -> Vec3
```

Any place on level ground in a circle around 0, everywhere as likely.

**Parameters**

- `radius`: `f32`

**Returns** `Vec3`

### part

```rust
fn part(&mut self) -> f32
```

Any number from 0 up to, but not, 1. It has as many digits as an f32.

**Returns** `f32`

### roll

```rust
fn roll(&mut self) -> u64
```

Any number of 64 bits.

**Returns** `u64`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Deserialize`, `Eq`, `PartialEq`, `Resource`, `Serialize`
