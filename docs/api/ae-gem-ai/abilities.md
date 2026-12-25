---
title: "Abilities"
description: "All kinds of tasks and facts that an application has."
kind: "resource"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Abilities

```rust
use ae_gem_ai::Abilities;
```

All kinds of tasks and facts that an application has.

## Functions

### tasks

```rust
fn tasks(&self) -> &[TaskKind]
```

All kinds of tasks.

**Returns** [`&[TaskKind]`](taskkind.md)

### facts

```rust
fn facts(&self) -> &[Fact]
```

Everything that can be asked, without what belongs to the behaviour itself, see
[`INNER`](index.md#inner).

**Returns** [`&[Fact]`](fact.md)

### task

```rust
fn task(&self, name: &str) -> Option<&TaskKind>
```

The kind of task with a name.

**Parameters**

- `name`: `&str`

**Returns** [`Option<&TaskKind>`](taskkind.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
