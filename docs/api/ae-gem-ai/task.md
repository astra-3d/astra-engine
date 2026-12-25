---
title: "Task"
description: "Something to do, by the name of a TaskKind, and what that is set to."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# Task

```rust
use ae_gem_ai::Task;
```

Something to do, by the name of a [`TaskKind`](taskkind.md), and what that is set to.

## Fields

### what

`String`

The name of the kind.

### with_next

`bool`

It goes on only as long as the next one does, and they begin together.

### set

[`BTreeMap<String, Set>`](set.md)

What is set to something else than usual. A text can be the name of a value for everything
that is a number or a target.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
