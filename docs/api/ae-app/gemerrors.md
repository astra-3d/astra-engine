---
title: "GemErrors"
description: "What is wrong with a project's list of gems."
kind: "struct"
package: "ae-app"
source: "crates/ae-app/src/gem.rs"
generated: true
---

# GemErrors

```rust
use astra_engine::app::GemErrors;
```

What is wrong with a project's list of gems. Everything is reported together.

## Fields

### missing

`Vec<(&'static str, &'static str)>`

Requirements that no added gem meets, as the gem that asks and the one it needs.

### duplicates

`Vec<&'static str>`

Gems that were added more than once.

### cycle

`Vec<&'static str>`

Gems that require each other in a circle, or require one that does.

### added_while_building

`Vec<&'static str>`

Gems added from inside [`Gem::build`](gem.md#build), where it is too late to sort them.

## Traits

`Clone`, `Debug`, `Default`, `Display`, `Eq`, `Error`, `PartialEq`
