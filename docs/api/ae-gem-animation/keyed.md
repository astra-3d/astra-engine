---
title: "Keyed"
description: "A value that can have keys."
kind: "trait"
package: "ae-gem-animation"
source: "gems/animation/shared/src/keys.rs"
generated: true
---

# Keyed

```rust
use ae_gem_animation::Keyed;
```

A value that can have keys.

## What it needs

| Name | What it does |
|---|---|
| [`Saved`](#saved) | How it is in a file. |
| [`save`](#save) | For a file. |
| [`load`](#load) | From a file. |
| [`parts`](#parts) | Its numbers. |
| [`of`](#of) | The value with some numbers. |

### Saved

```rust
type Saved;
```

How it is in a file.

### save

```rust
fn save(self) -> Self::Saved
```

For a file.

**Returns** `Self::Saved`

### load

```rust
fn load(saved: Self::Saved) -> Self
```

From a file.

**Parameters**

- `saved`: `Self::Saved`

**Returns** `Self`

### parts

```rust
fn parts(self) -> Vec4
```

Its numbers.

**Returns** `Vec4`

### of

```rust
fn of(parts: Vec4) -> Self
```

The value with some numbers.

**Parameters**

- `parts`: `Vec4`

**Returns** `Self`

## What it has

### beside

```rust
fn beside(parts: Vec4, _other: Vec4) -> Vec4
```

The same value on the side of another one, for turns, which have two sides.

**Parameters**

- `parts`: `Vec4`
- `_other`: `Vec4`

**Returns** `Vec4`
