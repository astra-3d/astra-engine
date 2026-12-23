---
title: "Settings"
description: "What a part is set to."
kind: "struct"
package: "ae-scene"
source: "crates/ae-scene/src/kind.rs"
generated: true
---

# Settings

```rust
use astra_engine_client::scene::Settings;
```

What a part is set to. Values that are missing, of the wrong kind or out of range become the
default or the nearest that is allowed, so a damaged file cannot do harm.

## Functions

| Name | What it does |
|---|---|
| [`switch`](#switch) | Whether something is on. |
| [`number`](#number) | A number. |
| [`whole`](#whole) | A number without digits after the point. |
| [`vector`](#vector) | Three numbers. |
| [`color`](#color) | A colour as people write it; see [`linear`](index.md#linear). |
| [`choice`](#choice) | The chosen name. |
| [`text`](#text) | A text or the path of a file. |
| [`object`](#object) | Another object of the scene. |
| [`is_used`](#is_used) | Whether a property is of use with the other settings. |

### switch

```rust
fn switch(&self, key: &str) -> bool
```

Whether something is on. False if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** `bool`

### number

```rust
fn number(&self, key: &str) -> f32
```

A number. 0 if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** `f32`

### whole

```rust
fn whole(&self, key: &str) -> i32
```

A number without digits after the point. 0 if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** `i32`

### vector

```rust
fn vector(&self, key: &str) -> [f32; 3]
```

Three numbers. 0 if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** `[f32; 3]`

### color

```rust
fn color(&self, key: &str) -> [f32; 3]
```

A colour as people write it; see [`linear`](index.md#linear). Black if there is no such
property.

**Parameters**

- `key`: `&str`

**Returns** `[f32; 3]`

### choice

```rust
fn choice(&self, key: &str) -> &'static str
```

The chosen name. Empty if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** `&'static str`

### text

```rust
fn text(&self, key: &str) -> &str
```

A text or the path of a file. The default, or empty, if nothing is set.

**Parameters**

- `key`: `&str`

**Returns** `&str`

### object

```rust
fn object(&self, key: &str) -> Option<ObjectId>
```

Another object of the scene. [`Objects`](objects.md) says which entity it is.

**Parameters**

- `key`: `&str`

**Returns** [`Option<ObjectId>`](objectid.md)

### is_used

```rust
fn is_used(&self, property: &Property) -> bool
```

Whether a property is of use with the other settings.

**Parameters**

- `property`: [`&Property`](property.md)

**Returns** `bool`

## Traits

`Clone`, `Copy`, `Debug`
