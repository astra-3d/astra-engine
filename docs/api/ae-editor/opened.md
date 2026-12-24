---
title: "Opened"
description: "The file that is open in a Panel."
kind: "struct"
package: "ae-editor"
source: "crates/ae-editor/src/opened.rs"
generated: true
---

# Opened

```rust
use ae_editor::Opened;
```

The file that is open in a [`Panel`](panel.md). Copies are the same one.

[`element`](opened.md#element) opens what [`Desk::file`](desk.md#file) says, and writes what was changed a
moment later. If something else changes the file, it is read again.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Nothing is open yet. |
| [`path`](#path) | The path of the file in the project. |
| [`get`](#get) | What is in it. |
| [`with`](#with) | Asks something about it. |
| [`create`](#create) | Makes a new file with a name that is still free, such as `films/film 2.afilm`, and opens it. |
| [`edit`](#edit) | Changes it. |
| [`bind`](#bind) | A signal that is always what the file says, and changes it when it is set. |
| [`number`](#number) | A field for a number. |
| [`switch`](#switch) | A switch. |
| [`line`](#line) | A field for a text. |
| [`one_of`](#one_of) | One of several texts. |
| [`hold`](#hold) | Changes from now on are one step to undo, however long they take, until it is called with false. |
| [`step`](#step) | One step back, or forwards again. |
| [`save`](#save) | Writes what is not in the file yet. |
| [`element`](#element) | The whole panel: a bar, and below it a body that is only there while a file is open. |

### new

```rust
fn new(desk: Desk) -> Self
```

Nothing is open yet.

**Parameters**

- `desk`: [`Desk`](desk.md)

**Returns** `Self`

### path

```rust
fn path(self) -> Option<String>
```

The path of the file in the project. It is followed.

**Returns** `Option<String>`

### get

```rust
fn get(self) -> Rc<T>
```

What is in it. It is followed.

**Returns** `Rc<T>`

### with

```rust
fn with<R>(self, ask: impl FnOnce(&T) -> R) -> R
```

Asks something about it. It is followed.

**Parameters**

- `ask`: `impl FnOnce(&T) -> R`

**Returns** `R`

### create

```rust
fn create(self, folder: &str, name: &str, ending: &'static str, value: &T)
```

Makes a new file with a name that is still free, such as `films/film 2.afilm`, and opens
it.

**Parameters**

- `folder`: `&str`
- `name`: `&str`
- `ending`: `&'static str`
- `value`: `&T`

### edit

```rust
fn edit(self, key: &str, change: impl FnOnce(&mut T))
```

Changes it. Changes with the same key that follow each other are one step to undo; an
empty key is always a step of its own.

**Parameters**

- `key`: `&str`
- `change`: `impl FnOnce(&mut T)`

### bind

```rust
fn bind<V: Clone + PartialEq + 'static>(
    self,
    key: impl Into<String>,
    read: impl Fn(&T) -> Option<V> + 'static,
    write: impl Fn(&mut T, V) + 'static,
) -> Option<Signal<V>>
```

A signal that is always what the file says, and changes it when it is set. None if the file
has nothing like it. `key` says what is changed, so that dragging is one step to undo.

**Parameters**

- `key`: `impl Into<String>`
- `read`: `impl Fn(&T) -> Option<V> + 'static`
- `write`: `impl Fn(&mut T, V) + 'static`

**Returns** `Option<Signal<V>>`

### number

```rust
fn number(
    self,
    name: impl Into<String>,
    [low, high]: [f64; 2],
    unit: &'static str,
    read: impl Fn(&T) -> Option<f32> + 'static,
    write: impl Fn(&mut T, f32) + 'static,
) -> Option<Element>
```

A field for a number. None if the file has nothing like it.

**Parameters**

- `name`: `impl Into<String>`
- `[low, high]`: `[f64; 2]`
- `unit`: `&'static str`
- `read`: `impl Fn(&T) -> Option<f32> + 'static`
- `write`: `impl Fn(&mut T, f32) + 'static`

**Returns** `Option<Element>`

### switch

```rust
fn switch(
    self,
    name: impl Into<String>,
    read: impl Fn(&T) -> Option<bool> + 'static,
    write: impl Fn(&mut T, bool) + 'static,
) -> Option<Element>
```

A switch.

**Parameters**

- `name`: `impl Into<String>`
- `read`: `impl Fn(&T) -> Option<bool> + 'static`
- `write`: `impl Fn(&mut T, bool) + 'static`

**Returns** `Option<Element>`

### line

```rust
fn line(
    self,
    name: impl Into<String>,
    read: impl Fn(&T) -> Option<String> + 'static,
    write: impl Fn(&mut T, String) + 'static,
) -> Option<Element>
```

A field for a text.

**Parameters**

- `name`: `impl Into<String>`
- `read`: `impl Fn(&T) -> Option<String> + 'static`
- `write`: `impl Fn(&mut T, String) + 'static`

**Returns** `Option<Element>`

### one_of

```rust
fn one_of(
    self,
    name: &'static str,
    all: Vec<String>,
    none: &str,
    read: impl Fn(&T) -> Option<String> + 'static,
    write: impl Fn(&mut T, String) + 'static,
) -> Option<Element>
```

One of several texts. If the file has another one, it is offered too. `none` is what is
said for an empty one.

**Parameters**

- `name`: `&'static str`
- `all`: `Vec<String>`
- `none`: `&str`
- `read`: `impl Fn(&T) -> Option<String> + 'static`
- `write`: `impl Fn(&mut T, String) + 'static`

**Returns** `Option<Element>`

### hold

```rust
fn hold(self, holds: bool)
```

Changes from now on are one step to undo, however long they take, until it is called
with false. That is for dragging.

**Parameters**

- `holds`: `bool`

### step

```rust
fn step(self, is_back: bool)
```

One step back, or forwards again.

**Parameters**

- `is_back`: `bool`

### save

```rust
fn save(self)
```

Writes what is not in the file yet.

### element

```rust
fn element(
    self,
    bar: Element,
    body: Element,
    hint: &'static str,
    changed: impl Fn() + 'static,
) -> Element
```

The whole panel: a bar, and below it a body that is only there while a file is open.
`changed` is called when another file was opened, and `hint` is said without one.

**Parameters**

- `bar`: `Element`
- `body`: `Element`
- `hint`: `&'static str`
- `changed`: `impl Fn() + 'static`

**Returns** `Element`

## Traits

`Clone`, `Copy`
