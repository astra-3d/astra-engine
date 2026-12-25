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
use astra_engine::scene::Settings;
```

What a part is set to. Values that are missing, of the wrong kind or out of range become the
default or the nearest that is allowed, so a damaged file cannot do harm.

## Constants

### ITEM

```rust
const ITEM: &'static str = "item";
```

The key under which each of [`list`](settings.md#list) has its value.

## Functions

| Name | What it does |
|---|---|
| [`of`](#of) | One value with what it can be, under the key [`ITEM`](settings.md#item). |
| [`holds`](#holds) | What a property holds. |
| [`value`](#value) | What something is set to, or its default. |
| [`list`](#list) | The items of a list. |
| [`group`](#group) | What is in a group. |
| [`switch`](#switch) | Whether something is on. |
| [`number`](#number) | A number. |
| [`whole`](#whole) | A number without digits after the point. |
| [`vector`](#vector) | Three numbers. |
| [`color`](#color) | A colour as people write it; see [`linear`](index.md#linear). |
| [`choice`](#choice) | The chosen name. |
| [`text`](#text) | A text or the path of a file. |
| [`object`](#object) | Another object of the scene. |
| [`is_used`](#is_used) | Whether a property is of use with the other settings. |

### of

```rust
fn of(item: &'static [Property; 1], value: &'a Value) -> Self
```

One value with what it can be, under the key [`ITEM`](settings.md#item).

**Parameters**

- `item`: [`&'static [Property; 1]`](property.md)
- `value`: [`&'a Value`](value.md)

**Returns** `Self`

### holds

```rust
fn holds(&self, key: &str) -> Option<Holds>
```

What a property holds.

**Parameters**

- `key`: `&str`

**Returns** [`Option<Holds>`](holds.md)

### value

```rust
fn value(&self, key: &str) -> Option<Value>
```

What something is set to, or its default. Nothing if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** [`Option<Value>`](value.md)

### list

```rust
fn list(&self, key: &str) -> impl Iterator<Item = Settings<'a>>
```

The items of a list. Each of them has its value under [`ITEM`](settings.md#item). Empty if
there is no such property.

**Parameters**

- `key`: `&str`

**Returns** [`impl Iterator<Item = Settings<'a>>`](settings.md)

### group

```rust
fn group(&self, key: &str) -> Settings<'a>
```

What is in a group. Empty if there is no such property.

**Parameters**

- `key`: `&str`

**Returns** [`Settings<'a>`](settings.md)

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
fn text(&self, key: &str) -> &'a str
```

A text or the path of a file. The default, or empty, if nothing is set.

**Parameters**

- `key`: `&str`

**Returns** `&'a str`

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
