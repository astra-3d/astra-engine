---
title: "Step"
description: "A way that somebody has gone."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Step

```rust
use ae_gem_ai::Step;
```

A way that somebody has gone.

## Fields

### from

`Option<String>`

The innermost state that it left. None if it only began.

### to

`String`

The innermost state to which it came.

### way

`Option<usize>`

Which one of [`Behaviour::ways`](behaviour.md#ways) it was. None if it was sent
there, or chose it by its score.

### ago

`f32`

How many seconds ago that was.

## Traits

`Clone`, `Debug`, `PartialEq`
