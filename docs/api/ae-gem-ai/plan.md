---
title: "Plan"
description: "A piece of a plan, with all that belongs to it."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/plans.rs"
generated: true
---

# Plan

```rust
use ae_gem_ai::Plan;
```

A piece of a plan, with all that belongs to it.

## Functions

### called

```rust
fn called(self, name: &'static str) -> Self
```

Gives it a name, which the editor shows.

**Parameters**

- `name`: `&'static str`

**Returns** `Self`

### on_enter

```rust
fn on_enter(self, act: impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static) -> Self
```

Does something whenever it begins.

**Parameters**

- `act`: [`impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

### on_leave

```rust
fn on_leave(self, act: impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static) -> Self
```

Does something whenever it ends: when it is done, has failed, or something
more important came.

**Parameters**

- `act`: [`impl Fn(&mut S, &mut One<'_>) + Send + Sync + 'static`](../ae-script/one.md)

**Returns** `Self`

## Traits

`Debug`
