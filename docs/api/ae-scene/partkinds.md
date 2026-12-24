---
title: "PartKinds"
description: "All kinds of parts that a project has."
kind: "resource"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# PartKinds

```rust
use astra_engine::scene::PartKinds;
```

All kinds of parts that a project has.

## Functions

| Name | What it does |
|---|---|
| [`add`](#add) | Adds a kind, or puts it in the place of the one with the same key. |
| [`offers`](#offers) | What the editor offers besides the objects that it knows itself. |
| [`look_after`](#look_after) | What else to set after somebody has changed some parts of an object, as those parts [wish](partkind.md#looked_after). |
| [`get`](#get) | The kind with a key. |
| [`company`](#company) | Those that [go along with](partkind.md#along_with) a part. |
| [`iter`](#iter) | All kinds, in the order in which they were added. |

### add

```rust
fn add(&mut self, kind: PartKind)
```

Adds a kind, or puts it in the place of the one with the same key.

**Parameters**

- `kind`: [`PartKind`](partkind.md)

### offers

```rust
fn offers(&self) -> &[Offer]
```

What the editor offers besides the objects that it knows itself.

**Returns** [`&[Offer]`](offer.md)

### look_after

```rust
fn look_after(&self, object: Object, changed: &[String]) -> Vec<Change>
```

What else to set after somebody has changed some parts of an object, as those parts
[wish](partkind.md#looked_after). A link has to be [over](object.md#over) its pattern.

**Parameters**

- `object`: [`Object`](object.md)
- `changed`: `&[String]`

**Returns** [`Vec<Change>`](change.md)

### get

```rust
fn get(&self, key: &str) -> Option<&PartKind>
```

The kind with a key.

**Parameters**

- `key`: `&str`

**Returns** [`Option<&PartKind>`](partkind.md)

### company

```rust
fn company(&self, key: &str) -> impl Iterator<Item = &PartKind>
```

Those that [go along with](partkind.md#along_with) a part.

**Parameters**

- `key`: `&str`

**Returns** [`impl Iterator<Item = &PartKind>`](partkind.md)

### iter

```rust
fn iter(&self) -> impl Iterator<Item = &PartKind>
```

All kinds, in the order in which they were added.

**Returns** [`impl Iterator<Item = &PartKind>`](partkind.md)

## Traits

`Clone`, `Component`, `Debug`, `Default`, `Resource`
