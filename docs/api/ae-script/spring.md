---
title: "Spring"
description: "A value that follows another one softly, wherever that goes: a camera behind its hero, a bar that shows health, a door that swings."
kind: "struct"
package: "ae-script"
source: "crates/ae-script/src/motion.rs"
generated: true
---

# Spring

```rust
use astra_engine::prelude::*;
```

A value that follows another one softly, wherever that goes: a camera behind its hero, a bar
that shows health, a door that swings. The same at 30 and at 240 frames a second.

```rust
use ae_script::Spring;

let mut height = Spring::new(0.0_f32);
for _ in 0..120 {
    height.follow(10.0, 0.3, 1.0 / 60.0);
}
assert!((height.value - 10.0).abs() < 0.01);
```

## Fields

### value

`T`

Where it is.

### speed

`T`

How fast it goes, in each second. A push is an addition to it.

## Functions

### new

```rust
fn new(value: T) -> Self
```

One that rests.

**Parameters**

- `value`: `T`

**Returns** `Self`

### follow

```rust
fn follow(&mut self, goal: T, seconds: f32, delta: f32) -> T
```

Follows without ever going too far. After `seconds` it has done nine tenths of the way.
`delta` is the time since the last time, [`Me::delta`](me.md#delta).

**Parameters**

- `goal`: `T`
- `seconds`: `f32`
- `delta`: `f32`

**Returns** `T`

### swing

```rust
fn swing(&mut self, goal: T, swings: f32, rest: f32, delta: f32) -> T
```

Follows and swings around the goal, `swings` times in each second. `rest` says how soon it
calms down: 0 is never, and 1 at once, without a swing.

**Parameters**

- `goal`: `T`
- `swings`: `f32`
- `rest`: `f32`
- `delta`: `f32`

**Returns** `T`

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
