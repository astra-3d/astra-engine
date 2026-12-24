---
title: "Sound"
description: "Sounds at places, music, and how loud everything is."
---

# Sound

Sound is a gem, so a game has it only if it asks for it:

```rust
use ae_gem_audio_client::AudioClientGem;
use astra_engine_client::prelude::*;

let mut app = App::new();
app.add_gem(AudioClientGem::default());
```

It plays WAV, OGG, FLAC and MP3 files. Put them into the project, for example into a folder `sounds`.

## Things that make sounds

The part **Sound** lets an object be heard as long as it is there: a fire, a radio, an engine. It is louder the nearer the camera is, and comes from the side on which it is. The ball around a selected object shows how far it is heard. **Heard: Everywhere** is for wind and music.

With **At once** turned off, it is silent until a script says `me.play()`. `me.stop()` ends it.

## Sounds from scripts

[`Audible`](../api/ae-gem-audio-client/audible.md) plays everything that is heard once:

```rust
use ae_gem_audio_client::{Audible, Sound, SoundPath};
use astra_engine_client::prelude::*;

script! {
    /// Knocks when it hits something.
    pub struct Barrel {
        /// What is heard when it breaks. It is chosen in the editor.
        crash: SoundPath = SoundPath::NONE,
    }
}

impl Script for Barrel {
    fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
        if hit.speed > 8.0 {
            me.play_sound(&self.crash);
            me.destroy();
        } else {
            let knock = Sound::new("sounds/knock.wav").volume(hit.speed / 8.0);
            me.play_sound(knock.varies(0.1));
        }
    }
}
```

The crash is heard to its end, although the barrel is gone. `varies` makes each knock a little higher or lower, so that many of them do not sound like a machine.

| For | Functions of `Sound` |
|---|---|
| How far it is heard | `reach(50.0)`, or `everywhere()` |
| How loud and how fast | `volume(0.5)`, `speed(1.2)`, `varies(0.1)` |
| Its group | `mix(Mix::Interface)` |

## Music, and how loud it is

`me.play_music("sounds/theme.ogg")` plays again and again. Another piece fades in while the old one fades out, and the same one just goes on, also when the scene begins again.

Each sound belongs to a group: effects, voices, music or interface. `me.set_volume(Mix::Music, 0.5)` sets one, for example from a slider:

```rust
use ae_gem_audio_client::{Audible, Mix};
use astra_engine_client::prelude::*;

script! {
    /// On a slider for the music. The next time, it is as it was left.
    pub struct MusicSlider {}
}

impl Script for MusicSlider {
    fn start(&mut self, me: &mut Me) {
        let volume: f32 = me.saved("music").unwrap_or(0.7);
        me.set_volume(Mix::Music, volume);
    }

    fn on_change(&mut self, me: &mut Me, _: Entity, value: f32) {
        me.set_volume(Mix::Music, value);
        me.save("music", &value);
    }
}
```

With `me.set_game_speed(0.0)` effects and voices wait, while music and the clicks of a menu go on.

## Many sounds

Thousands of things can make sounds. Only the 48 loudest are really heard, and the others go on unheard until somebody comes near. 10,000 of them take about 1 ms in a frame. `Volumes::most` changes how many are heard.
