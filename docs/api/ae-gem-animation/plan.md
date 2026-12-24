---
title: "Plan"
description: "A graph that fits to the movements of a model."
kind: "struct"
package: "ae-gem-animation"
source: "gems/animation/shared/src/graph.rs"
generated: true
---

# Plan

```rust
use ae_gem_animation::Plan;
```

A graph that fits to the movements of a model. Many characters share one.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Finds everything that a graph names. |
| [`is_empty`](#is_empty) | Whether it has no layers, as that of [`Figure::over`](figure.md#over). |
| [`motions`](#motions) | The skeleton and the movements. |
| [`value_names`](#value_names) | The names of all values, those of [`Auto`](auto.md) first. |

### new

```rust
fn new(graph: &Graph, motions: Arc<Motions>) -> Result<Self, GraphError>
```

Finds everything that a graph names.

#### Errors

If something is not there, or the graph makes no sense.

**Parameters**

- `graph`: [`&Graph`](graph.md)
- `motions`: [`Arc<Motions>`](motions.md)

**Returns** [`Result<Self, GraphError>`](grapherror.md)

### is_empty

```rust
fn is_empty(&self) -> bool
```

Whether it has no layers, as that of [`Figure::over`](figure.md#over).

**Returns** `bool`

### motions

```rust
fn motions(&self) -> &Arc<Motions>
```

The skeleton and the movements.

**Returns** [`&Arc<Motions>`](motions.md)

### value_names

```rust
fn value_names(&self) -> impl Iterator<Item = &str>
```

The names of all values, those of [`Auto`](auto.md) first.

**Returns** `impl Iterator<Item = &str>`

## Traits

`Clone`, `Debug`
