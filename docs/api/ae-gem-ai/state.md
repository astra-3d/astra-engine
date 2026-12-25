---
title: "State"
description: "Something that it does until a way leads to another state."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# State

```rust
use ae_gem_ai::State;
```

Something that it does until a way leads to another state.

## Fields

### name

`String`

Its name. No other one has the same.

### inside

`String`

The state that it is a part of, or nothing.

### begins

[`Begins`](begins.md)

How it chooses the first of the states inside of it.

### does

[`Vec<Task>`](task.md)

What it does, one after the other.

### again

`bool`

When all is done, it begins again.

### score

[`Vec<Score>`](score.md)

How much it matters, if the best one is chosen. These are multiplied.

### file

`String`

Another file whose states are inside of it.

### at

`Option<[f32; 2]>`

Where an editor shows it.

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
