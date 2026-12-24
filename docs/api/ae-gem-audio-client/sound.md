---
title: "Sound"
description: "A sound that is played once, with Audible::play_sound."
kind: "struct"
package: "ae-gem-audio-client"
source: "gems/audio/client/src/sound.rs"
generated: true
---

# Sound

```rust
use ae_gem_audio_client::Sound;
```

A sound that is played once, with [`Audible::play_sound`](audible.md#play_sound).

```rust
use ae_gem_audio_client::Sound;

let step = Sound::new("sounds/step.wav").volume(0.4).varies(0.1).reach(15.0);
```

## Functions

| Name | What it does |
|---|---|
| [`new`](#new) | A file of the project. |
| [`volume`](#volume) | How loud it is. |
| [`speed`](#speed) | How fast it is played. |
| [`varies`](#varies) | Makes it a little faster or slower each time, by at most this part, so that steps and shots do not sound like a machine. |
| [`reach`](#reach) | How many metres away it can be heard. |
| [`everywhere`](#everywhere) | It is heard everywhere and from both sides, like the clicks of a menu. |
| [`mix`](#mix) | The group to which it belongs. |

### new

```rust
fn new(file: impl Into<String>) -> Self
```

A file of the project. It is heard at the place of whoever plays it, up to 30 m away.

**Parameters**

- `file`: `impl Into<String>`

**Returns** `Self`

### volume

```rust
fn volume(self, volume: f32) -> Self
```

How loud it is. 1 is as in the file.

**Parameters**

- `volume`: `f32`

**Returns** `Self`

### speed

```rust
fn speed(self, speed: f32) -> Self
```

How fast it is played. 2 is twice as fast, and higher.

**Parameters**

- `speed`: `f32`

**Returns** `Self`

### varies

```rust
fn varies(self, part: f32) -> Self
```

Makes it a little faster or slower each time, by at most this part, so that steps and
shots do not sound like a machine. 0.1 is a good beginning.

**Parameters**

- `part`: `f32`

**Returns** `Self`

### reach

```rust
fn reach(self, metres: f32) -> Self
```

How many metres away it can be heard.

**Parameters**

- `metres`: `f32`

**Returns** `Self`

### everywhere

```rust
fn everywhere(self) -> Self
```

It is heard everywhere and from both sides, like the clicks of a menu.

**Returns** `Self`

### mix

```rust
fn mix(self, mix: Mix) -> Self
```

The group to which it belongs.

**Parameters**

- `mix`: [`Mix`](mix.md)

**Returns** `Self`

## Traits

`Clone`, `Debug`, `From`, `PartialEq`
