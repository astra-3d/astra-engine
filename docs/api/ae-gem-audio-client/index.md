---
title: "ae-gem-audio-client"
description: "Sounds at places in the world, music, and how loud everything is."
source: "gems/audio/client"
generated: true
---

# ae-gem-audio-client

Sounds at places in the world, music, and how loud everything is.

An object with a [`Speaker`](speaker.md) makes a sound as long as it is there: a fire, a radio, an engine.
Scripts play everything else with [`Audible`](audible.md):

```rust
use ae_gem_audio_client::{Audible, Mix, Sound};
use astra_engine_client::prelude::*;

script! {
    /// Clicks when something hits it.
    struct Crate {}
}
impl Script for Crate {
    fn start(&mut self, me: &mut Me) {
        me.play_music("sounds/theme.ogg");
        me.set_volume(Mix::Music, 0.5);
    }
    fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
        let loud = (hit.speed / 5.0).min(1.0);
        me.play_sound(Sound::new("sounds/knock.wav").volume(loud).varies(0.1));
    }
}
```

WAV, OGG, FLAC and MP3 files can be played. Small ones are read once in the background, and
those of more than a megabyte while they play.

## Many sounds

Thousands of things can make sounds at the same time. Only the [loudest](volumes.md#most) where
the camera is are really mixed. The others go on unheard, and are at the right place when
somebody comes near. `cargo bench -p ae-gem-audio-client` measures it.

## Limits

Walls do not make sounds quieter, rooms have no echo, and the pitch of what drives by does not
change. Without loudspeakers everything goes on in silence.

## Network

Nothing here is sent. Each player hears what happens in their own world.

## Structs

| Name | What it is |
|---|---|
| [`AudioClientGem`](audioclientgem.md) | Lets a game be heard. |
| [`Playing`](playing.md) | Whether a [`Speaker`](speaker.md) is heard at the moment, or would be if somebody was near. |
| [`Sound`](sound.md) | A sound that is played once, with [`Audible::play_sound`](audible.md#play_sound). |
| [`SoundPath`](soundpath.md) | A sound of the project that is chosen in the editor, as a field of a script. |
| [`Speaker`](speaker.md) | Something that makes a sound, such as a fire, a radio or an engine. |
| [`Volumes`](volumes.md) | How loud everything is, and how much is heard at the same time. |

## Enums

| Name | What it is |
|---|---|
| [`Mix`](mix.md) | Sounds that get louder and quieter together, as players set them. |

## Traits

| Name | What it is |
|---|---|
| [`Audible`](audible.md) | Sounds for [`Me`](../ae-script/me.md). |

## Functions

### count

```rust
fn count(world: &World) -> [usize; 2]
```

How many sounds go on, and how many of them are heard.

**Parameters**

- `world`: `&World`

**Returns** `[usize; 2]`

## Constants

### ENDINGS

```rust
const ENDINGS: &[&str] = _;
```

The files that can be played.

### SOUND

```rust
const SOUND: &str = "sound";
```

The key of the part that makes a sound.
