//! What scripts can do with sounds.

use std::path::Path;

use astra_engine_client::prelude::*;
use astra_engine_client::scene::Shown;

use crate::sound::{Mix, Playing, Sound, Speaker};
use crate::voices::{Voices, Volumes};

/// How long one piece of music takes to become another, in milliseconds.
const CROSSFADE: u64 = 1200;

/// Sounds for [`Me`]. Paths are those of files in the project, such as `"sounds/coin.wav"`.
///
/// Without the [gem](crate::AudioClientGem), as in a test of the rules, all of this is silent.
pub trait Audible {
    /// Plays a sound once at the place of the object. It is heard to its end, also if the object
    /// goes away in the meantime: `me.play_sound("sounds/coin.wav")`. [`Sound`] has more to
    /// choose from.
    fn play_sound(&mut self, sound: impl Into<Sound>);
    /// Plays the [`Speaker`] of the object from its beginning.
    fn play(&mut self);
    /// Lets the [`Speaker`] of the object be silent.
    fn stop(&mut self);
    /// Whether the [`Speaker`] of the object plays, also if nobody is near enough to hear it.
    fn is_playing(&self) -> bool;
    /// Plays music again and again. What was played before fades out. If it is the same, it just
    /// goes on, so a scene that begins again does not interrupt it.
    fn play_music(&mut self, file: &str);
    /// Lets the music fade out.
    fn stop_music(&mut self);
    /// How loud a group of sounds is. 1 is as usual.
    fn volume(&self, mix: Mix) -> f32;
    /// Makes a group of sounds louder or quieter, such as from a slider of a menu.
    fn set_volume(&mut self, mix: Mix, volume: f32);
}

fn full(me: &Me<'_>, file: &str) -> std::path::PathBuf {
    let folder = me.resource::<Shown>().map(|s| s.folder());
    folder.unwrap_or(Path::new("")).join(file)
}

impl Audible for Me<'_> {
    fn play_sound(&mut self, sound: impl Into<Sound>) {
        let sound = sound.into();
        if sound.file.is_empty() {
            return;
        }
        let place = self.place();
        let file = full(self, &sound.file);
        let Some(mut voices) = self.world().get_resource_mut::<Voices>() else {
            return;
        };
        let varied = 1.0 + voices.chance() * sound.varies.clamp(0.0, 0.9);
        let speaker = Speaker {
            file: Some(file.into()),
            volume: sound.volume,
            speed: (sound.speed * varied).clamp(0.05, 8.0),
            is_loop: false,
            starts: true,
            from: 0.0,
            mix: sound.mix,
            range: sound.range,
        };
        voices.begin(None, &speaker, (place.sector, place.local));
    }

    fn play(&mut self) {
        let Some(speaker) = self.get::<Speaker>().cloned() else {
            return;
        };
        let (entity, place) = (self.entity(), self.place());
        let Some(mut voices) = self.world().get_resource_mut::<Voices>() else {
            return;
        };
        let voice = voices.begin(Some(entity), &speaker, (place.sector, place.local));
        if let Some(mut playing) = self.get_mut::<Playing>() {
            *playing = Playing {
                voice,
                has_begun: true,
            };
        }
    }

    fn stop(&mut self) {
        if let Some(mut playing) = self.get_mut::<Playing>() {
            // Also if it would only begin in this frame.
            (playing.voice, playing.has_begun) = (None, true);
        }
    }

    fn is_playing(&self) -> bool {
        self.get::<Playing>().is_some_and(|p| p.voice.is_some())
    }

    fn play_music(&mut self, file: &str) {
        let file = full(self, file);
        let Some(mut voices) = self.world().get_resource_mut::<Voices>() else {
            return;
        };
        let now = voices
            .music
            .and_then(|n| voices.all.iter().find(|v| v.number == n));
        if now.is_some_and(|v| *v.file == *file) {
            return;
        }
        let had_music = voices.music.take();
        if let Some(old) = had_music {
            voices.end(old, CROSSFADE);
        }
        let speaker = Speaker {
            file: Some(file.into()),
            volume: 1.0,
            speed: 1.0,
            is_loop: true,
            starts: true,
            from: 0.0,
            mix: Mix::Music,
            range: None,
        };
        voices.music = voices.begin(None, &speaker, Default::default());
        if had_music.is_some()
            && let Some(new) = voices.all.last_mut()
        {
            new.fade = CROSSFADE;
        }
    }

    fn stop_music(&mut self) {
        let Some(mut voices) = self.world().get_resource_mut::<Voices>() else {
            return;
        };
        if let Some(old) = voices.music.take() {
            voices.end(old, CROSSFADE);
        }
    }

    fn volume(&self, mix: Mix) -> f32 {
        self.resource::<Volumes>()
            .map_or(1.0, |v| v.groups[mix as usize])
    }

    fn set_volume(&mut self, mix: Mix, volume: f32) {
        if volume.is_finite()
            && let Some(mut volumes) = self.world().get_resource_mut::<Volumes>()
        {
            volumes.groups[mix as usize] = volume.max(0.0);
        }
    }
}
