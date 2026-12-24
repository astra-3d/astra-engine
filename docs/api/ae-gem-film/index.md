---
title: "ae-gem-film"
description: "Films: cameras, characters, sounds, effects and settings on one timeline."
source: "gems/film/shared"
generated: true
---

# ae-gem-film

Films inside of a game: cameras, characters, sounds, effects and settings on one timeline.

A film is a file that ends with `.afilm`, see [`Reel`](reel.md). The part `Film` of an object plays it,
and scripts do so with [`Filmed`](filmed.md):

```rust
use ae_gem_film::{Cue, FilmEnded, Filmed};
use astra_engine::prelude::*;

script! {
    /// Shows how the gate opens.
    pub struct Gate {}
}

impl Script for Gate {
    fn start(&mut self, me: &mut Me) {
        me.play_film("films/gate.afilm");
        me.listen(|_: &mut Self, _: &mut Me, cue: &Cue| println!("now: {}", cue.name));
        me.listen(|_: &mut Self, me: &mut Me, _: &FilmEnded| me.destroy());
    }
}
```

## Owns

The time of films, and what it does to objects: places, movements, settings, and scripts that
wait. Cameras, sounds and effects are in `ae-gem-film-client`.

## How it works

Everything in a film follows from its time alone, so one can go to any moment of it. Only who
walks because he is moved, and the soft change from one movement to the next, need the ticks
before. The film has the last word in each tick, after scripts and bodies.

## Limits

A body that falls or is pushed keeps its own speed while a film moves it. Give things that a
film moves a body that is moved by scripts, or none.

## Network

Nothing is sent. A server that plays a film moves its objects, and they are replicated like
everything that moves. Start the same film on clients to see its cameras.
Nothing is kept.

## Structs

| Name | What it is |
|---|---|
| [`Actor`](actor.md) | What an object does. |
| [`Cue`](cue.md) | Scripts hear this when a film comes to one of its marks. |
| [`Film`](film.md) | A film that an entity plays. |
| [`FilmCamera`](filmcamera.md) | A camera that is only in the film. |
| [`FilmEnded`](filmended.md) | Scripts hear this when a film has come to its end, or was [skipped](filmed.md#skip_film), but not if it was stopped. |
| [`FilmGem`](filmgem.md) | Lets films play. |
| [`Filming`](filming.md) | The part of [`FixedLast`](../ae-app/fixedlast.md) in which films move their objects. |
| [`Mark`](mark.md) | A moment that scripts are told about. |
| [`Noise`](noise.md) | A sound. |
| [`Reel`](reel.md) | A film as in its file, which ends with `.afilm`. |
| [`Seen`](seen.md) | Which camera is seen: the one before with the part of the one now, from 0 to 1. |
| [`Set`](set.md) | A value of a [`Setting`](setting.md) at a time. |
| [`Setting`](setting.md) | A setting of a part that changes, such as how bright a lamp is. |
| [`Shot`](shot.md) | A time in which one camera is seen. |
| [`Spark`](spark.md) | An effect, such as smoke. |
| [`Take`](take.md) | A movement that somebody does. |
| [`Who`](who.md) | An object of the scene. |

## Enums

| Name | What it is |
|---|---|
| [`ReelError`](reelerror.md) | Why a film cannot be used. |

## Traits

| Name | What it is |
|---|---|
| [`Filmed`](filmed.md) | Films for [`Me`](../ae-script/me.md). |

## Constants

### ANGLE

```rust
const ANGLE: f32 = 40.0;
```

The angle of a [`FilmCamera`](filmcamera.md) without keys.

### FILM

```rust
const FILM: &str = "film";
```

The key of the part for films.

### REEL

```rust
const REEL: &str = "afilm";
```

How files with films end.

### SEEN

```rust
const SEEN: (&str, &str) = _;
```

The part and the setting with which [`Setting`](setting.md) shows an object or hides it.
