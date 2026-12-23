---
title: "ExitRequest"
description: "Lets a system end the application after the current tick."
kind: "resource"
package: "ae-app"
source: "crates/ae-app/src/exit.rs"
generated: true
---

# ExitRequest

```rust
use astra_engine::prelude::*;
```

Lets a system end the application after the current tick.

## Functions

### exit

```rust
fn exit(&mut self, exit: AppExit)
```

Ends the application after this tick. An error is not replaced by a later request.

**Parameters**

- `exit`: [`AppExit`](appexit.md)

### requested

```rust
fn requested(&self) -> Option<AppExit>
```

What was requested, if anything.

**Returns** [`Option<AppExit>`](appexit.md)

## Traits

`Component`, `Debug`, `Default`, `Resource`
