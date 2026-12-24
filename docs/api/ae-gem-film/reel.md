---
title: "Reel"
description: "A film as in its file, which ends with .afilm."
kind: "struct"
package: "ae-gem-film"
source: "gems/film/shared/src/reel.rs"
generated: true
---

# Reel

```rust
use ae_gem_film::Reel;
```

A film as in its file, which ends with `.afilm`.

## Fields

### seconds

`f32`

How long it is.

### repeats

`bool`

It begins again at its end.

### goes_back

`bool`

Afterwards everything is where and how it was before.

### cameras

[`Vec<FilmCamera>`](filmcamera.md)

The cameras.

### shots

[`Vec<Shot>`](shot.md)

Which camera is seen when.

### actors

[`Vec<Actor>`](actor.md)

Who does what.

### sounds

[`Vec<Noise>`](noise.md)

What is heard.

### effects

[`Vec<Spark>`](spark.md)

Smoke, sparks and the like.

### marks

[`Vec<Mark>`](mark.md)

What scripts are told.

## Functions

| Name | What it does |
|---|---|
| [`read`](#read) | Reads a file. |
| [`from_text`](#from_text) | Reads the text of a file. |
| [`to_text`](#to_text) | The text of its file. |
| [`sort`](#sort) | Puts everything in the order of its time, as [`Film`](film.md) needs it. |
| [`camera`](#camera) | The number of a camera. |
| [`seen`](#seen) | Which camera is seen at a time. |

### read

```rust
fn read(path: impl AsRef<Path>) -> Result<Self, ReelError>
```

Reads a file.

#### Errors

If it is not there or not a film.

**Parameters**

- `path`: `impl AsRef<Path>`

**Returns** [`Result<Self, ReelError>`](reelerror.md)

### from_text

```rust
fn from_text(text: &str) -> Result<Self, ReelError>
```

Reads the text of a file.

#### Errors

If it is not a film.

**Parameters**

- `text`: `&str`

**Returns** [`Result<Self, ReelError>`](reelerror.md)

### to_text

```rust
fn to_text(&self) -> String
```

The text of its file.

**Returns** `String`

### sort

```rust
fn sort(&mut self)
```

Puts everything in the order of its time, as [`Film`](film.md) needs it.

### camera

```rust
fn camera(&self, name: &str) -> Option<usize>
```

The number of a camera.

**Parameters**

- `name`: `&str`

**Returns** `Option<usize>`

### seen

```rust
fn seen(&self, time: f32) -> Option<Seen>
```

Which camera is seen at a time. None if it is that of the game all the time.

**Parameters**

- `time`: `f32`

**Returns** [`Option<Seen>`](seen.md)

## Traits

`Clone`, `Debug`, `Default`, `Deserialize`, `PartialEq`, `Serialize`
