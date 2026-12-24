---
title: "State"
description: "The states of a machine."
kind: "trait"
package: "ae-script"
source: "crates/ae-script/src/state.rs"
generated: true
---

# State

```rust
use astra_engine::prelude::*;
```

The states of a machine. [`states!`](index.md#states) writes this.

## What it needs

### ALL

```rust
const ALL: &'static [Self];
```

All of them. It begins in the first.

### name

```rust
fn name(self) -> &'static str
```

The name as in the code.

**Returns** `&'static str`

### outer

```rust
fn outer(self) -> Option<Self>
```

The state that it is a part of.

**Returns** `Option<Self>`
