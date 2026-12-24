---
title: "Paths"
description: "What is known about the ground and the ways on it."
kind: "resource"
package: "ae-gem-navigation"
source: "gems/navigation/shared/src/lib.rs"
generated: true
---

# Paths

```rust
use ae_gem_navigation::Paths;
```

What is known about the ground and the ways on it.

## Functions

### tiles

```rust
fn tiles(&self) -> usize
```

How many tiles of ground it knows. For tools.

**Returns** `usize`

### goals

```rust
fn goals(&self) -> usize
```

How many places somebody is on the way to. For tools.

**Returns** `usize`

## Traits

`Component`, `Default`, `Resource`
