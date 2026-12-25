---
title: "TaskKind"
description: "A kind of task, which every behaviour can use by its name."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# TaskKind

```rust
use ae_gem_ai::TaskKind;
```

A kind of task, which every behaviour can use by its name.

```rust
use ae_gem_ai::Does;
use ae_gem_ai::mind::{AddMind, Setting, TaskKind};
use astra_engine::prelude::*;

const HOW: &[Setting] =
    &[Setting::number("high", "High", "How far it goes up.", 1.0, (0.0, 10.0), "m")];

let mut app = App::new();
app.add_task(TaskKind::new("float", "Floats up.", HOW, |me, job| {
    me.walk(Vec3::Y * me.delta());
    if job.seconds() > job.number("high") { Does::Done } else { Does::Busy }
}));
```

## Fields

### name

`&'static str`

Its name in files and for people. Changing it breaks files.

### about

`&'static str`

What it does, in a sentence.

### group

`&'static str`

With which others it is shown.

### settings

[`&'static [Setting]`](setting.md)

What it can be set to, up to [`MOST_SETTINGS`](index.md#most_settings).

### is_endless

`bool`

It never ends by itself.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A task that is done by thousands at the same time. |
| [`alone`](#alone) | A task that can change everything in the world. |
| [`on_leave`](#on_leave) | Does something when the task ends, also if it is interrupted. |
| [`in_group`](#in_group) | Shows it together with others. |
| [`endless`](#endless) | Says that it never ends by itself, so that nobody waits for it. |

### new

```rust
fn new(
    name: &'static str,
    about: &'static str,
    settings: &'static [Setting],
    act: impl Fn(&mut One<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static,
) -> Self
```

A task that is done by thousands at the same time. It is called in every tick until it is
done or has failed.

**Parameters**

- `name`: `&'static str`
- `about`: `&'static str`
- `settings`: [`&'static [Setting]`](setting.md)
- `act`: [`impl Fn(&mut One<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

### alone

```rust
fn alone(
    name: &'static str,
    about: &'static str,
    settings: &'static [Setting],
    act: impl Fn(&mut Me<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static,
) -> Self
```

A task that can change everything in the world. Those run one after the other, once all
others have run, so they are for what is rare.

**Parameters**

- `name`: `&'static str`
- `about`: `&'static str`
- `settings`: [`&'static [Setting]`](setting.md)
- `act`: [`impl Fn(&mut Me<'_>, &mut Job<'_>) -> Does + Send + Sync + 'static`](../ae-script/me.md)

**Returns** `Self`

### on_leave

```rust
fn on_leave(
    self,
    act: impl Fn(&mut One<'_>, &mut Job<'_>) + Send + Sync + 'static,
) -> Self
```

Does something when the task ends, also if it is interrupted.

**Parameters**

- `act`: [`impl Fn(&mut One<'_>, &mut Job<'_>) + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

### in_group

```rust
fn in_group(self, group: &'static str) -> Self
```

Shows it together with others.

**Parameters**

- `group`: `&'static str`

**Returns** `Self`

### endless

```rust
fn endless(self) -> Self
```

Says that it never ends by itself, so that nobody waits for it.

**Returns** `Self`

## Traits

`Clone`, `Debug`
