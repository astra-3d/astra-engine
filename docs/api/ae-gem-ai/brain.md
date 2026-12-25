---
title: "Brain"
description: "Lets an object do what a Behaviour says."
kind: "component"
package: "ae-gem-ai"
source: "gems/ai/shared/src/mind/brain.rs"
generated: true
---

# Brain

```rust
use ae_gem_ai::Brain;
```

Lets an object do what a [`Behaviour`](behaviour.md) says. The part "Behaviour" of a scene
adds it.

An entity that gets it also gets `Transform`.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | Somebody who follows a behaviour. |
| [`file`](#file) | The path of its file. |
| [`path`](#path) | The states in which it is, from the outside to the inside. |
| [`state`](#state) | The innermost state in which it is. |
| [`is_in`](#is_in) | Whether it is in a state, or in one inside of it. |
| [`seconds_in`](#seconds_in) | For how many seconds it has been in a state, or in those inside of it. |
| [`tasks`](#tasks) | The names of the tasks that go on now, those of the outer states first. |
| [`trail`](#trail) | The last ways that it has gone, the oldest first. |
| [`value`](#value) | What a value is. |
| [`values`](#values) | All values with their names. |
| [`set`](#set) | Changes a value. |
| [`add`](#add) | Adds to a number. |
| [`fire`](#fire) | Tells it that something has happened. |
| [`fire_by`](#fire_by) | The same, with who was behind it. |
| [`go`](#go) | Goes to a state in the next tick, wherever it is. |
| [`follow`](#follow) | Goes on with another behaviour, such as the same one after somebody has changed it. |
| [`keep`](#keep) | What it has to know to go on at another time, such as in a saved game. |
| [`restore`](#restore) | Goes on with what was kept. |
| [`events`](#events) | The names of all events for which a way waits. |

### new

```rust
fn new(file: &str, plan: Arc<Ready>) -> Self
```

Somebody who follows a behaviour. `file` is a name for it, usually its path.

**Parameters**

- `file`: `&str`
- `plan`: [`Arc<Ready>`](ready.md)

**Returns** `Self`

### file

```rust
fn file(&self) -> &str
```

The path of its file.

**Returns** `&str`

### path

```rust
fn path(&self) -> Vec<&str>
```

The states in which it is, from the outside to the inside. Empty before its first tick.

**Returns** `Vec<&str>`

### state

```rust
fn state(&self) -> Option<&str>
```

The innermost state in which it is. Nothing before its first tick.

**Returns** `Option<&str>`

### is_in

```rust
fn is_in(&self, state: &str) -> bool
```

Whether it is in a state, or in one inside of it.

**Parameters**

- `state`: `&str`

**Returns** `bool`

### seconds_in

```rust
fn seconds_in(&self, state: &str) -> f32
```

For how many seconds it has been in a state, or in those inside of it. 0 if it is not.

**Parameters**

- `state`: `&str`

**Returns** `f32`

### tasks

```rust
fn tasks(&self) -> Vec<&'static str>
```

The names of the tasks that go on now, those of the outer states first.

**Returns** `Vec<&'static str>`

### trail

```rust
fn trail(&self) -> Vec<Step>
```

The last ways that it has gone, the oldest first.

**Returns** [`Vec<Step>`](step.md)

### value

```rust
fn value(&self, name: &str) -> Thing
```

What a value is. Nothing if there is none with this name.

**Parameters**

- `name`: `&str`

**Returns** [`Thing`](thing.md)

### values

```rust
fn values(&self) -> Vec<(&str, Thing)>
```

All values with their names.

**Returns** [`Vec<(&str, Thing)>`](thing.md)

### set

```rust
fn set(&mut self, name: &str, to: impl Into<Thing>) -> bool
```

Changes a value. False if there is none with this name.

**Parameters**

- `name`: `&str`
- `to`: [`impl Into<Thing>`](thing.md)

**Returns** `bool`

### add

```rust
fn add(&mut self, name: &str, more: f32) -> bool
```

Adds to a number. False if there is none with this name.

**Parameters**

- `name`: `&str`
- `more`: `f32`

**Returns** `bool`

### fire

```rust
fn fire(&mut self, name: &str) -> bool
```

Tells it that something has happened. Ways that wait for it are gone in the next tick, and
after that it is forgotten. False if none ever waits for it.

**Parameters**

- `name`: `&str`

**Returns** `bool`

### fire_by

```rust
fn fire_by(&mut self, name: &str, who: impl Into<Thing>) -> bool
```

The same, with who was behind it. Behaviours know them as `who`.

**Parameters**

- `name`: `&str`
- `who`: [`impl Into<Thing>`](thing.md)

**Returns** `bool`

### go

```rust
fn go(&mut self, state: &str) -> bool
```

Goes to a state in the next tick, wherever it is. False if there is none.

**Parameters**

- `state`: `&str`

**Returns** `bool`

### follow

```rust
fn follow(&mut self, plan: Arc<Ready>)
```

Goes on with another behaviour, such as the same one after somebody has changed it. It
stays in the state with the same name, where its tasks begin anew, and values with the
same name stay as they are.

**Parameters**

- `plan`: [`Arc<Ready>`](ready.md)

### keep

```rust
fn keep(&self) -> Kept
```

What it has to know to go on at another time, such as in a saved game. Objects and places
are not in it.

**Returns** [`Kept`](kept.md)

### restore

```rust
fn restore(&mut self, kept: &Kept)
```

Goes on with what was kept. Its tasks begin anew.

**Parameters**

- `kept`: [`&Kept`](kept.md)

### events

```rust
fn events(&self) -> impl Iterator<Item = &str>
```

The names of all events for which a way waits.

**Returns** `impl Iterator<Item = &str>`

## Traits

`Component`, `Debug`
