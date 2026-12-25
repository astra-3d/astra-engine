---
title: "MindError"
description: "Why a behaviour could not be used."
kind: "enum"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/file.rs"
generated: true
---

# MindError

```rust
use ae_gem_ai::MindError;
```

Why a behaviour could not be used.

## Variants

### Read

The file cannot be read.

- `String`
- `Error`

### Text

The file is no behaviour.

- `Error`

### Unknown

It names something that is not there: what it is, the name, and where.

- `&'static str`
- `String`
- `String`

### Wrong

It cannot be done: what is wrong, and where.

- `&'static str`
- `String`

## Functions

### state

```rust
fn state(&self) -> Option<&str>
```

The state in which the mistake is, or the one that a way leads to.

**Returns** `Option<&str>`

## Traits

`Debug`, `Display`, `Error`
