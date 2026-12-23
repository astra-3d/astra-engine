---
title: "AppExit"
description: "How an application ended."
kind: "enum"
package: "ae-app"
source: "crates/ae-app/src/exit.rs"
generated: true
---

# AppExit

```rust
use astra_engine::prelude::*;
```

How an application ended. Return it from `main`.

## Variants

### Success

Everything went well.

### Error

Something went wrong; the process ends with this code.

- `NonZeroU8`

## Constants

### ERROR

```rust
const ERROR: Self = _;
```

An error with code 1.

## Traits

`Clone`, `Copy`, `Debug`, `Default`, `Eq`, `PartialEq`, `Termination`
