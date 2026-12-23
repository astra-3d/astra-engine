---
title: "Script"
description: "What an object does."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/lib.rs"
generated: true
---

# Script

```rust
use astra_engine_client::prelude::*;
```

What an object does. All times are optional.

Within one tick or frame, all scripts of one kind run, and then those of the next. Which
kind comes first is not promised.

## What it has

| Name | What it does |
|---|---|
| [`start`](#start) | Once, before the first of the others. |
| [`update`](#update) | Every frame. |
| [`late_update`](#late_update) | Every frame, after everything has moved and children have followed their parents. |
| [`fixed_update`](#fixed_update) | Every tick, which always takes the same time. |
| [`on_collision_enter`](#on_collision_enter) | When the object, or a part of its body, begins to touch something solid. |
| [`on_collision_exit`](#on_collision_exit) | When it no longer touches something solid, which may be gone already. |
| [`on_trigger_enter`](#on_trigger_enter) | When something comes into it, if it is a trigger, or when it goes into one. |
| [`on_trigger_exit`](#on_trigger_exit) | When it is out again. |
| [`on_destroy`](#on_destroy) | When the object or this script on it goes, and when the game stops in the editor. |

### start

```rust
fn start(&mut self, me: &mut Me<'_>)
```

Once, before the first of the others.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### update

```rust
fn update(&mut self, me: &mut Me<'_>)
```

Every frame. For what is seen, and for keys that were just pressed.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### late_update

```rust
fn late_update(&mut self, me: &mut Me<'_>)
```

Every frame, after everything has moved and children have followed their parents. For
cameras and whatever else looks at others.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### fixed_update

```rust
fn fixed_update(&mut self, me: &mut Me<'_>)
```

Every tick, which always takes the same time. For rules and movement that must not
depend on how fast the computer is.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)

### on_collision_enter

```rust
fn on_collision_enter(&mut self, me: &mut Me<'_>, hit: &Collision)
```

When the object, or a part of its body, begins to touch something solid. Once for each
two colliders. This and the three below need a gem that notices it, such as physics.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `hit`: [`&Collision`](collision.md)

### on_collision_exit

```rust
fn on_collision_exit(&mut self, me: &mut Me<'_>, other: Entity)
```

When it no longer touches something solid, which may be gone already.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_trigger_enter

```rust
fn on_trigger_enter(&mut self, me: &mut Me<'_>, other: Entity)
```

When something comes into it, if it is a trigger, or when it goes into one.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_trigger_exit

```rust
fn on_trigger_exit(&mut self, me: &mut Me<'_>, other: Entity)
```

When it is out again. What was in there may be gone already.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
- `other`: `Entity`

### on_destroy

```rust
fn on_destroy(&mut self, me: &mut Me<'_>)
```

When the object or this script on it goes, and when the game stops in the editor.

**Parameters**

- `me`: [`&mut Me<'_>`](me.md)
