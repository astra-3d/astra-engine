---
title: "Usable"
description: "Something that others can use, each at a place of their own."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/uses.rs"
generated: true
---

# Usable

```rust
use ae_gem_ai::Usable;
```

Something that others can use, each at a place of their own.

```rust
use ae_gem_ai::Usable;
use astra_engine::prelude::*;

// A bench for two. They sit beside each other and look ahead.
let bench = Usable::new(["sit"]).with_spot(Vec3::X * -0.4, 0.0).with_spot(Vec3::X * 0.4, 0.0);
assert_eq!(bench.spots().len(), 2);
```

An entity that gets it also gets `Transform`.

## Fields

### rests

`f32`

How long nobody can have a place again after somebody has left it, in seconds.

### movement

`Arc<str>`

The movement that the model of somebody does who uses it, or nothing. Behaviours begin it
if they are built with the feature `animation`.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Something for one or more purposes. |
| [`with_spot`](#with_spot) | Adds a place for one, seen from the object, in metres. |
| [`words`](#words) | What it is for. |
| [`spots`](#spots) | The places at it, with where somebody looks there. |

### new

```rust
fn new<'a>(words: impl IntoIterator<Item = &'a str>) -> Self
```

Something for one or more purposes. As long as it has no spots, one can use it from where
it is.

**Parameters**

- `words`: `impl IntoIterator<Item = &'a str>`

**Returns** `Self`

### with_spot

```rust
fn with_spot(self, at: Vec3, turn: f32) -> Self
```

Adds a place for one, seen from the object, in metres. `turn` is where somebody looks who
is there, in degrees to the left from where the object looks.

**Parameters**

- `at`: `Vec3`
- `turn`: `f32`

**Returns** `Self`

### words

```rust
fn words(&self) -> impl Iterator<Item = &str>
```

What it is for.

**Returns** `impl Iterator<Item = &str>`

### spots

```rust
fn spots(&self) -> &[(Vec3, f32)]
```

The places at it, with where somebody looks there.

**Returns** `&[(Vec3, f32)]`

## Traits

`Clone`, `Component`, `Debug`, `Default`, `PartialEq`
