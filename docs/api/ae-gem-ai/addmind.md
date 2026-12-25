---
title: "AddMind"
description: "Adds tasks and facts to an application."
kind: "trait"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# AddMind

```rust
use ae_gem_ai::AddMind;
```

Adds tasks and facts to an application.

## What it needs

### add_task

```rust
fn add_task(&mut self, task: TaskKind) -> &mut Self
```

Adds a kind of task. One with the same name is replaced.

**Parameters**

- `task`: [`TaskKind`](taskkind.md)

**Returns** `&mut Self`

### add_fact

```rust
fn add_fact(&mut self, fact: Fact) -> &mut Self
```

Adds a fact. One with the same name is replaced.

**Parameters**

- `fact`: [`Fact`](fact.md)

**Returns** `&mut Self`
