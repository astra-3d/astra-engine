---
title: "Film"
description: "A film that an entity plays."
kind: "component"
package: "ae-gem-film"
source: "gems/film/shared/src/play.rs"
generated: true
---

# Film

```rust
use ae_gem_film::Film;
```

A film that an entity plays. It goes when the film is over.

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A film from its beginning. |
| [`reel`](#reel) | What is in it. |
| [`time`](#time) | At which second it is. |
| [`seen`](#seen) | Which second is seen between two ticks, where `fraction` of the time to the next one has passed. |
| [`runs`](#runs) | Whether time goes on in it. |
| [`run`](#run) | Lets time go on, or stand still. |
| [`stay`](#stay) | Lets it stand still at its end, instead of being over. |
| [`seek`](#seek) | Goes to a time. |
| [`skip`](#skip) | Goes to the end, and tells all marks on the way. |
| [`jumped`](#jumped) | Goes up whenever time has jumped, so that sounds have to begin again. |
| [`change`](#change) | Goes on with another film at the same time, as while somebody works on it. |
| [`end`](#end) | Ends the film of an entity where it is. |

### new

```rust
fn new(reel: Arc<Reel>) -> Self
```

A film from its beginning.

**Parameters**

- `reel`: [`Arc<Reel>`](reel.md)

**Returns** `Self`

### reel

```rust
fn reel(&self) -> &Arc<Reel>
```

What is in it.

**Returns** [`&Arc<Reel>`](reel.md)

### time

```rust
fn time(&self) -> f32
```

At which second it is.

**Returns** `f32`

### seen

```rust
fn seen(&self, fraction: f32, tick: f32) -> f32
```

Which second is seen between two ticks, where `fraction` of the time to the next one has
passed. Things that move smoothly are there too.

**Parameters**

- `fraction`: `f32`
- `tick`: `f32`

**Returns** `f32`

### runs

```rust
fn runs(&self) -> bool
```

Whether time goes on in it.

**Returns** `bool`

### run

```rust
fn run(&mut self, runs: bool)
```

Lets time go on, or stand still.

**Parameters**

- `runs`: `bool`

### stay

```rust
fn stay(&mut self, stays: bool)
```

Lets it stand still at its end, instead of being over. That is for tools.

**Parameters**

- `stays`: `bool`

### seek

```rust
fn seek(&mut self, seconds: f32)
```

Goes to a time. No marks are told on the way.

**Parameters**

- `seconds`: `f32`

### skip

```rust
fn skip(&mut self)
```

Goes to the end, and tells all marks on the way.

### jumped

```rust
fn jumped(&self) -> u32
```

Goes up whenever time has jumped, so that sounds have to begin again.

**Returns** `u32`

### change

```rust
fn change(&mut self, reel: Arc<Reel>)
```

Goes on with another film at the same time, as while somebody works on it. What the old
one has moved goes back first.

**Parameters**

- `reel`: [`Arc<Reel>`](reel.md)

### end

```rust
fn end(world: &mut World, entity: Entity)
```

Ends the film of an entity where it is.

**Parameters**

- `world`: `&mut World`
- `entity`: `Entity`

## Traits

`Clone`, `Component`, `Debug`
