---
title: "Job"
description: "A task that goes on: what it is set to, and what it remembers."
kind: "struct"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/kinds.rs"
generated: true
---

# Job

```rust
use ae_gem_ai::Job;
```

A task that goes on: what it is set to, and what it remembers.

## Functions

| Name | What it does |
|---|---|
| [`number`](#number) | A number that it is set to. |
| [`is_on`](#is_on) | Whether something is on. |
| [`text`](#text) | A text, a choice or a file. |
| [`vector`](#vector) | Three numbers. |
| [`target`](#target) | An object or a place, whichever it is. |
| [`object`](#object) | The object of a target. |
| [`place`](#place) | Where a target is. |
| [`seconds`](#seconds) | For how many seconds it has been going on. |
| [`is_first`](#is_first) | Whether this is its first tick. |
| [`memo`](#memo) | Something of its own that it remembers until it is over. |
| [`change`](#change) | Changes the value that is named by a setting. |
| [`add`](#add) | Adds to the number that is named by a setting. |
| [`fire`](#fire) | Lets something happen, for the ways that wait for it. |

### number

```rust
fn number(&self, key: &str) -> f32
```

A number that it is set to. 0 if there is no such setting.

**Parameters**

- `key`: `&str`

**Returns** `f32`

### is_on

```rust
fn is_on(&self, key: &str) -> bool
```

Whether something is on.

**Parameters**

- `key`: `&str`

**Returns** `bool`

### text

```rust
fn text(&self, key: &str) -> &str
```

A text, a choice or a file.

**Parameters**

- `key`: `&str`

**Returns** `&str`

### vector

```rust
fn vector(&self, key: &str) -> Vec3
```

Three numbers.

**Parameters**

- `key`: `&str`

**Returns** `Vec3`

### target

```rust
fn target(&self, key: &str) -> Thing
```

An object or a place, whichever it is.

**Parameters**

- `key`: `&str`

**Returns** [`Thing`](thing.md)

### object

```rust
fn object(&self, key: &str) -> Option<Entity>
```

The object of a target.

**Parameters**

- `key`: `&str`

**Returns** `Option<Entity>`

### place

```rust
fn place(&self, key: &str) -> Option<Position>
```

Where a target is. For an enemy that is where it was noticed last.

**Parameters**

- `key`: `&str`

**Returns** [`Option<Position>`](../ae-world/position.md)

### seconds

```rust
fn seconds(&self) -> f32
```

For how many seconds it has been going on.

**Returns** `f32`

### is_first

```rust
fn is_first(&self) -> bool
```

Whether this is its first tick.

**Returns** `bool`

### memo

```rust
fn memo<T: Any + Default + Send + Sync>(&mut self) -> &mut T
```

Something of its own that it remembers until it is over.

**Returns** `&mut T`

### change

```rust
fn change(&mut self, key: &str, to: impl Into<Thing>)
```

Changes the value that is named by a setting.

**Parameters**

- `key`: `&str`
- `to`: [`impl Into<Thing>`](thing.md)

### add

```rust
fn add(&mut self, key: &str, more: f32)
```

Adds to the number that is named by a setting.

**Parameters**

- `key`: `&str`
- `more`: `f32`

### fire

```rust
fn fire(&mut self, name: &str)
```

Lets something happen, for the ways that wait for it.

**Parameters**

- `name`: `&str`

## Traits

`Debug`
