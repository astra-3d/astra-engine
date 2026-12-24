---
title: "Audible"
description: "Sounds for Me."
kind: "trait"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/audible.rs"
generated: true
---

# Audible

```rust
use ae_gem_audio_client::Audible;
```

Sounds for [`Me`](../ae-script/me.md). Paths are those of files in the project, such as `"sounds/coin.wav"`.

Without the [gem](audioclientgem.md), as in a test of the rules, all of this is silent.

## What it needs

| Name | What it does |
|---|---|
| [`play_sound`](#play_sound) | Plays a sound once at the place of the object. |
| [`play`](#play) | Plays the [`Speaker`](speaker.md) of the object from its beginning. |
| [`stop`](#stop) | Lets the [`Speaker`](speaker.md) of the object be silent. |
| [`is_playing`](#is_playing) | Whether the [`Speaker`](speaker.md) of the object plays, also if nobody is near enough to hear it. |
| [`play_music`](#play_music) | Plays music again and again. |
| [`stop_music`](#stop_music) | Lets the music fade out. |
| [`volume`](#volume) | How loud a group of sounds is. |
| [`set_volume`](#set_volume) | Makes a group of sounds louder or quieter, such as from a slider of a menu. |

### play_sound

```rust
fn play_sound(&mut self, sound: impl Into<Sound>)
```

Plays a sound once at the place of the object. It is heard to its end, also if the object
goes away in the meantime: `me.play_sound("sounds/coin.wav")`. [`Sound`](sound.md) has more to
choose from.

**Parameters**

- `sound`: [`impl Into<Sound>`](sound.md)

### play

```rust
fn play(&mut self)
```

Plays the [`Speaker`](speaker.md) of the object from its beginning.

### stop

```rust
fn stop(&mut self)
```

Lets the [`Speaker`](speaker.md) of the object be silent.

### is_playing

```rust
fn is_playing(&self) -> bool
```

Whether the [`Speaker`](speaker.md) of the object plays, also if nobody is near enough to hear it.

**Returns** `bool`

### play_music

```rust
fn play_music(&mut self, file: &str)
```

Plays music again and again. What was played before fades out. If it is the same, it just
goes on, so a scene that begins again does not interrupt it.

**Parameters**

- `file`: `&str`

### stop_music

```rust
fn stop_music(&mut self)
```

Lets the music fade out.

### volume

```rust
fn volume(&self, mix: Mix) -> f32
```

How loud a group of sounds is. 1 is as usual.

**Parameters**

- `mix`: [`Mix`](mix.md)

**Returns** `f32`

### set_volume

```rust
fn set_volume(&mut self, mix: Mix, volume: f32)
```

Makes a group of sounds louder or quieter, such as from a slider of a menu.

**Parameters**

- `mix`: [`Mix`](mix.md)
- `volume`: `f32`
