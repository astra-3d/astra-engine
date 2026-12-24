//! Which sounds go on, and which of them are heard.

use std::path::Path;
use std::sync::Arc;

use astra_engine_client::prelude::*;

use crate::library::{Known, Library};
use crate::output::{Handle, Output, Start, within};
use crate::sound::{Mix, Playing, Speaker};

/// How loud everything is, and how much is heard at the same time.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Volumes {
    /// Of everything. 1 is as usual.
    pub all: f32,
    /// Of each group, in the order of [`Mix::ALL`].
    pub groups: [f32; Mix::COUNT],
    /// The most voices that are heard at once. Only the loudest are, and the others go on
    /// unheard, so a crowd costs no more than this.
    pub most: usize,
}

impl Default for Volumes {
    fn default() -> Self {
        Self {
            all: 1.0,
            groups: [1.0; Mix::COUNT],
            most: 48,
        }
    }
}

/// With more voices than this, those that are not heard are only looked at in every fourth frame.
const MANY: usize = 256;

/// Quieter than this is not heard.
const SILENT: f32 = 0.002;

type At = (Sector, Vec3);

/// Something that goes on, whether or not it is heard.
pub(crate) struct Voice {
    pub number: u64,
    /// The one with the [`Speaker`]. What is only played once has none.
    pub owner: Option<Entity>,
    pub file: Arc<Path>,
    pub volume: f32,
    pub speed: f32,
    pub mix: Mix,
    pub is_loop: bool,
    pub range: Option<[f32; 2]>,
    pub at: At,
    /// Seconds from its beginning.
    pub elapsed: f64,
    /// Time that has not been added yet.
    behind: f64,
    /// Once that is known.
    pub length: Option<f64>,
    /// How loud it is where the camera is, and from which side.
    pub heard: (f32, f32),
    /// What it was told the last time.
    told: (f32, f32, f32),
    handle: Option<Handle>,
    /// In milliseconds.
    pub fade: u64,
    is_over: bool,
}

/// Everything that goes on.
#[derive(Resource, Default)]
pub(crate) struct Voices {
    pub all: Vec<Voice>,
    next: u64,
    /// Fading music and its volume are not in the way of the next one.
    pub music: Option<u64>,
    /// The game is held from outside.
    pub is_held: bool,
    ranks: Vec<(f32, usize)>,
    chance: u32,
    frame: usize,
}

impl Voices {
    /// Begins something, and gives its number.
    pub fn begin(&mut self, owner: Option<Entity>, sound: &Speaker, at: At) -> Option<u64> {
        let file = Arc::clone(sound.file.as_ref()?);
        self.next += 1;
        self.all.push(Voice {
            number: self.next,
            owner,
            file,
            volume: sound.volume,
            speed: sound.speed,
            mix: sound.mix,
            is_loop: sound.is_loop,
            range: sound.range,
            at,
            elapsed: f64::from(sound.from.max(0.0)),
            behind: 0.0,
            length: None,
            heard: (0.0, 0.0),
            told: (0.0, 0.0, 0.0),
            handle: None,
            fade: 0,
            is_over: false,
        });
        Some(self.next)
    }

    /// Lets something go within so many milliseconds.
    pub fn end(&mut self, number: u64, fade: u64) {
        if let Some(voice) = self.all.iter_mut().find(|v| v.number == number) {
            voice.stop(fade);
        }
    }

    /// Between -1 and 1. Good enough for sounds.
    pub fn chance(&mut self) -> f32 {
        self.chance = self
            .chance
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.chance >> 8) as f32 / 8_388_608.0 - 1.0
    }

    /// How many are really heard.
    pub fn count_heard(&self) -> usize {
        let is_heard = |v: &&Voice| !v.is_over && v.told.0 > 0.0;
        self.all.iter().filter(is_heard).count()
    }
}

impl Voice {
    fn stop(&mut self, fade: u64) {
        if let Some(mut handle) = self.handle.take() {
            handle.stop(within(fade));
        }
        self.told.0 = 0.0;
        self.is_over = true;
    }
}

/// Where the player hears.
struct Ear {
    at: At,
    back: Quat,
}

impl Ear {
    /// How loud something is, from 0 to 1, and from which side, from -1 to 1.
    fn hears(&self, at: At, [near, reach]: [f32; 2]) -> (f32, f32) {
        let way = at.1 - self.at.1 + at.0.way_from(self.at.0);
        let far = way.length();
        if far >= reach {
            return (0.0, 0.0);
        }
        // Half as loud at twice the distance, and quietly to nothing at the end.
        let near = near.clamp(0.01, reach);
        let left = 1.0 - ((far - near) / (reach - near).max(1e-3)).clamp(0.0, 1.0);
        let loud = near / far.max(near) * (left * (2.0 - left)).min(1.0);
        // Never quite to one side, as both ears hear everything. What is close is all around.
        let side = (self.back * way).x / far.max(1e-3);
        (loud, side * 0.8 * (far / near).min(1.0))
    }
}

/// Lets those begin that do so by themselves, or again if they got another file.
pub(crate) fn begin(
    mut voices: ResMut<Voices>,
    mut library: ResMut<Library>,
    mut changed: Query<(Entity, &Speaker, &mut Playing), Changed<Speaker>>,
) {
    for (entity, speaker, mut playing) in &mut changed {
        if let Some(file) = &speaker.file {
            // So that it is there when it is needed.
            library.get(file);
        }
        if let Some(number) = playing.voice {
            let voice = voices.all.iter().find(|v| v.number == number);
            if voice.is_none_or(|v| Some(&v.file) == speaker.file.as_ref()) {
                continue;
            }
        } else if playing.has_begun || !speaker.starts {
            continue;
        }
        if speaker.file.is_some() {
            playing.has_begun = true;
            playing.voice = voices.begin(Some(entity), speaker, At::default());
        }
    }
}

type Owner = (
    &'static Speaker,
    &'static mut Playing,
    Option<(&'static Sector, &'static Transform)>,
);

/// Lets time go on, and lets the loudest be heard.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mix(
    time: Res<FrameTime>,
    speed: Res<GameSpeed>,
    volumes: Res<Volumes>,
    mut voices: ResMut<Voices>,
    mut library: ResMut<Library>,
    mut output: ResMut<Output>,
    mut owners: Query<Owner>,
    cameras: Query<(&Sector, &Transform, Option<&Elsewhere>), With<Camera>>,
) {
    library.listen();
    let Voices {
        all,
        ranks,
        is_held,
        frame,
        ..
    } = &mut *voices;
    let is_paused = speed.0 == 0.0;
    let waits = |mix: Mix| *is_held || is_paused && mix.waits_in_pause();
    for mix in Mix::ALL {
        let volume = volumes.groups[mix as usize] * volumes.all;
        output.set(mix, volume.max(0.0), waits(mix));
    }
    if all.is_empty() {
        return;
    }
    let ear = cameras.iter().next().map(|(sector, transform, other)| {
        let own = (*sector, *transform);
        let (sector, transform) = other.map_or(own, |o| (o.sector, o.transform));
        Ear {
            at: (sector, transform.translation),
            back: transform.rotation.inverse(),
        }
    });
    let elapsed = time.real.as_secs_f64();
    *frame = frame.wrapping_add(1);
    let is_many = all.len() > MANY;
    ranks.clear();
    for (i, voice) in all.iter_mut().enumerate() {
        if voice.is_over {
            continue;
        }
        voice.behind += elapsed;
        let is_unheard = voice.told.0 == 0.0 && voice.length.is_some();
        if is_many && is_unheard && !(i + *frame).is_multiple_of(4) {
            continue;
        }
        let elapsed = std::mem::take(&mut voice.behind);
        if let Some(owner) = voice.owner {
            let own = owners.get_mut(owner).ok();
            let Some((speaker, _, at)) = own.filter(|o| o.1.voice == Some(voice.number)) else {
                // It is gone, or was told to stop or to begin again.
                voice.stop(60);
                continue;
            };
            (voice.volume, voice.speed) = (speaker.volume, speaker.speed);
            (voice.mix, voice.range) = (speaker.mix, speaker.range);
            if let Some((sector, transform)) = at {
                voice.at = (*sector, transform.translation);
            }
        }
        if voice.length.is_none() {
            let known = library.get(&voice.file);
            voice.length = known.length();
            if matches!(known, Known::Broken) {
                voice.is_over = true;
            }
            if voice.length.is_none() {
                continue;
            }
        } else if !waits(voice.mix) {
            voice.elapsed += elapsed * f64::from(voice.speed);
        }
        let length = voice.length.unwrap_or_default();
        if voice.elapsed >= length {
            if !voice.is_loop || length <= 0.0 {
                // The loudspeakers may be a little behind, and end by themselves.
                if voice.handle.as_ref().is_none_or(Handle::is_over) || voice.elapsed > length + 0.5
                {
                    voice.is_over = true;
                }
            } else {
                voice.elapsed %= length;
            }
        }
        let (loud, side) = match (voice.range, &ear) {
            (None, _) => (1.0, 0.0),
            (Some(range), Some(ear)) => ear.hears(voice.at, range),
            // Without a camera, nobody is anywhere.
            (Some(_), None) => (0.0, 0.0),
        };
        voice.heard = (loud * voice.volume.max(0.0), side);
        if voice.heard.0 > SILENT && !voice.is_over {
            // Those that are heard already have a small advantage, or two would take turns.
            let advantage = if voice.told.0 > 0.0 { 1.2 } else { 1.0 };
            ranks.push((voice.heard.0 * advantage, i));
        } else if !voice.is_over && voice.told.0 > 0.0 {
            silence(voice);
        }
    }
    if ranks.len() > volumes.most {
        ranks.select_nth_unstable_by(volumes.most, |a, b| b.0.total_cmp(&a.0));
        for (_, i) in ranks.drain(volumes.most..) {
            if all[i].told.0 > 0.0 {
                silence(&mut all[i]);
            }
        }
    }
    for &(_, i) in &*ranks {
        let voice = &mut all[i];
        let new = (voice.heard.0, voice.heard.1, voice.speed);
        if let Some(handle) = &mut voice.handle {
            let is_other = (new.0 - voice.told.0).abs() > 0.01 * voice.told.0
                || (new.1 - voice.told.1).abs() > 0.01;
            if is_other {
                handle.set(new.0, new.1);
                (voice.told.0, voice.told.1) = (new.0, new.1);
            }
            if new.2 != voice.told.2 {
                handle.set_speed(f64::from(new.2));
                voice.told.2 = new.2;
            }
        } else {
            let start = Start {
                path: &voice.file,
                mix: voice.mix,
                volume: new.0,
                side: new.1,
                speed: f64::from(new.2),
                at: voice.elapsed,
                is_loop: voice.is_loop,
                // One that begins in the middle would crackle.
                fade: if voice.elapsed > 0.05 { 60 } else { voice.fade },
            };
            // The next time that it was silent is another beginning.
            if voice.told.0 == 0.0 {
                voice.handle = output.play(library.get(&voice.file), &start, volumes.most);
            }
            voice.told = new;
        }
    }
    let mut gone = false;
    for voice in all.iter().filter(|v| v.is_over) {
        gone = true;
        if let Some(owner) = voice.owner
            && let Ok((_, mut playing, _)) = owners.get_mut(owner)
            && playing.voice == Some(voice.number)
        {
            playing.voice = None;
        }
    }
    if gone {
        all.retain(|v| !v.is_over);
    }
}

/// It goes on, but is not heard for now.
fn silence(voice: &mut Voice) {
    if let Some(mut handle) = voice.handle.take() {
        handle.stop(within(60));
    }
    voice.told.0 = 0.0;
}

pub(crate) fn hold(mut voices: ResMut<Voices>, volumes: Res<Volumes>, mut output: ResMut<Output>) {
    voices.is_held = true;
    for mix in Mix::ALL {
        let volume = volumes.groups[mix as usize] * volumes.all;
        output.set(mix, volume.max(0.0), true);
    }
}

pub(crate) fn go_on(mut voices: ResMut<Voices>) {
    voices.is_held = false;
}
