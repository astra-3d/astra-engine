---
title: "Saves"
description: "What Me::save has kept, and the file in which it is."
kind: "resource"
package: "ae-script"
source: "crates/ae-script/src/store.rs"
generated: true
---

# Saves

```rust
use astra_engine_client::script::Saves;
```

What [`Me::save`](me.md#save) has kept, and the file in which it is.

It is written in the background, at most once in a second, and once more at the end. The file
is replaced as a whole, so a crash leaves the old one or the new one and never half of it.

## Functions

### at

```rust
fn at(path: impl Into<PathBuf>) -> Self
```

In a file of your own. Set it before the game starts.

**Parameters**

- `path`: `impl Into<PathBuf>`

**Returns** `Self`

### nowhere

```rust
fn nowhere() -> Self
```

Only until the game ends. For tests.

**Returns** `Self`

### path

```rust
fn path(&self) -> Option<&Path>
```

The file, if there is one.

**Returns** `Option<&Path>`

## Traits

`Component`, `Default`, `Drop`, `Resource`
