---
title: "Filmed"
description: "Films for Me."
kind: "trait"
package: "ae-gem-film"
source: "gems/film/shared/src/script.rs"
generated: true
---

# Filmed

```rust
use ae_gem_film::Filmed;
```

Films for [`Me`](../ae-script/me.md). An object plays one film at a time.

## What it needs

| Name | What it does |
|---|---|
| [`play_film`](#play_film) | Plays a film of the project from its beginning: `me.play_film("films/intro.afilm")`. |
| [`start_film`](#start_film) | Plays the film of the part `Film` from its beginning. |
| [`stop_film`](#stop_film) | Ends the film where it is. |
| [`skip_film`](#skip_film) | Goes to the end of the film at once. |
| [`pause_film`](#pause_film) | Lets the film stand still, or go on. |
| [`film_time`](#film_time) | At which second the film is. |
| [`seek_film`](#seek_film) | Goes to a second of the film. |
| [`is_film_on`](#is_film_on) | Whether any film with cameras is played, so that a player should not be asked for anything. |

### play_film

```rust
fn play_film(&mut self, file: &str) -> bool
```

Plays a film of the project from its beginning: `me.play_film("films/intro.afilm")`. False
if it cannot be read.

**Parameters**

- `file`: `&str`

**Returns** `bool`

### start_film

```rust
fn start_film(&mut self) -> bool
```

Plays the film of the part `Film` from its beginning. False if there is none.

**Returns** `bool`

### stop_film

```rust
fn stop_film(&mut self)
```

Ends the film where it is.

### skip_film

```rust
fn skip_film(&mut self)
```

Goes to the end of the film at once. All marks up to there are told, so that a game does
not miss anything if the player does not want to see it.

### pause_film

```rust
fn pause_film(&mut self, waits: bool)
```

Lets the film stand still, or go on.

**Parameters**

- `waits`: `bool`

### film_time

```rust
fn film_time(&self) -> Option<f32>
```

At which second the film is. None if none is played.

**Returns** `Option<f32>`

### seek_film

```rust
fn seek_film(&mut self, seconds: f32)
```

Goes to a second of the film.

**Parameters**

- `seconds`: `f32`

### is_film_on

```rust
fn is_film_on(&mut self) -> bool
```

Whether any film with cameras is played, so that a player should not be asked for
anything.

**Returns** `bool`
