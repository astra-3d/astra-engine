//! The loudspeakers.

use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use astra_engine_client::prelude::*;
use kira::sound::FromFileError;
use kira::sound::PlaybackState;
use kira::sound::static_sound::StaticSoundHandle;
use kira::sound::streaming::{StreamingSoundData, StreamingSoundHandle};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Capacities, Decibels, DefaultBackend, Tween};

use crate::library::Known;
use crate::sound::Mix;

/// What is really heard: one for each voice that is loud enough.
pub(crate) enum Handle {
    Whole(StaticSoundHandle),
    Long(Box<StreamingSoundHandle<FromFileError>>),
}

pub(crate) fn within(milliseconds: u64) -> Tween {
    Tween {
        duration: Duration::from_millis(milliseconds),
        ..Tween::default()
    }
}

/// Loudness from 0 on, as the library wants it.
fn decibels(volume: f32) -> Decibels {
    if volume > 0.001 {
        Decibels(20.0 * volume.log10())
    } else {
        Decibels::SILENCE
    }
}

impl Handle {
    pub fn set(&mut self, volume: f32, side: f32) {
        // Long enough not to crackle, and too short to be noticed.
        let soon = within(25);
        match self {
            Self::Whole(h) => {
                h.set_volume(decibels(volume), soon);
                h.set_panning(side, soon);
            }
            Self::Long(h) => {
                h.set_volume(decibels(volume), soon);
                h.set_panning(side, soon);
            }
        }
    }

    pub fn set_speed(&mut self, speed: f64) {
        match self {
            Self::Whole(h) => h.set_playback_rate(speed, within(25)),
            Self::Long(h) => h.set_playback_rate(speed, within(25)),
        }
    }

    pub fn stop(&mut self, fade: Tween) {
        match self {
            Self::Whole(h) => h.stop(fade),
            Self::Long(h) => h.stop(fade),
        }
    }

    pub fn is_over(&self) -> bool {
        let state = match self {
            Self::Whole(h) => h.state(),
            Self::Long(h) => h.state(),
        };
        state == PlaybackState::Stopped
    }
}

struct Device {
    _manager: AudioManager<DefaultBackend>,
    tracks: [TrackHandle; Mix::COUNT],
}

/// The loudspeakers, once something wants to be heard.
#[derive(Resource)]
pub(crate) struct Output {
    device: Option<Mutex<Device>>,
    /// Not asked for again, as there are none or nobody wants to hear anything.
    is_silent: bool,
    /// What the tracks were set to: how loud, and whether they wait.
    set: [(f32, bool); Mix::COUNT],
}

/// How a voice begins.
pub(crate) struct Start<'a> {
    pub path: &'a Path,
    pub mix: Mix,
    pub volume: f32,
    pub side: f32,
    pub speed: f64,
    pub at: f64,
    pub is_loop: bool,
    /// In milliseconds.
    pub fade: u64,
}

impl Output {
    pub fn new(is_silent: bool) -> Self {
        Self {
            device: None,
            is_silent,
            set: [(1.0, false); Mix::COUNT],
        }
    }

    fn open(most: usize) -> Result<Device, String> {
        let settings = AudioManagerSettings::<DefaultBackend> {
            capacities: Capacities {
                sub_track_capacity: Mix::COUNT,
                ..Capacities::default()
            },
            ..AudioManagerSettings::default()
        };
        let mut manager = AudioManager::new(settings).map_err(|e| e.to_string())?;
        let mut tracks = Vec::new();
        for _ in 0..Mix::COUNT {
            // Voices that fade out still count.
            let track = TrackBuilder::new().sound_capacity(most * 2 + 16);
            tracks.push(manager.add_sub_track(track).map_err(|e| e.to_string())?);
        }
        let tracks = tracks.try_into().map_err(|_| "tracks are missing")?;
        Ok(Device {
            _manager: manager,
            tracks,
        })
    }

    fn device(&mut self, most: usize) -> Option<&mut Device> {
        if self.device.is_none() && !self.is_silent {
            match Self::open(most) {
                Ok(device) => {
                    self.device = Some(device.into());
                    // They are as loud as usual.
                    self.set = [(1.0, false); Mix::COUNT];
                }
                Err(error) => {
                    log::warn!("there is no sound: {error}");
                    self.is_silent = true;
                }
            }
        }
        let device = self.device.as_mut()?;
        Some(device.get_mut().unwrap_or_else(|e| e.into_inner()))
    }

    /// Lets something be heard. Nothing if there are no loudspeakers.
    pub fn play(&mut self, known: &Known, start: &Start<'_>, most: usize) -> Option<Handle> {
        let track = &mut self.device(most)?.tracks[start.mix as usize];
        let (volume, fade) = (decibels(start.volume), within(start.fade));
        let handle = match known {
            Known::Whole(data) => {
                let mut data = data
                    .volume(volume)
                    .panning(start.side)
                    .playback_rate(start.speed)
                    .start_position(start.at)
                    .fade_in_tween(fade);
                if start.is_loop {
                    data = data.loop_region(..);
                }
                track.play(data).ok().map(Handle::Whole)
            }
            Known::Long(_) => {
                let data = StreamingSoundData::from_file(start.path).ok()?;
                let mut data = data
                    .volume(volume)
                    .panning(start.side)
                    .playback_rate(start.speed)
                    .start_position(start.at)
                    .fade_in_tween(fade);
                if start.is_loop {
                    data = data.loop_region(..);
                }
                track.play(data).ok().map(|h| Handle::Long(h.into()))
            }
            Known::Waits | Known::Broken => None,
        };
        if handle.is_none() {
            log::debug!(file = %start.path.display(), "this sound is not heard");
        }
        handle
    }

    /// Says how loud a group is, and whether it waits.
    pub fn set(&mut self, mix: Mix, volume: f32, waits: bool) {
        let now = &mut self.set[mix as usize];
        let Some(device) = &mut self.device else {
            return;
        };
        if *now == (volume, waits) {
            return;
        }
        let device = device.get_mut().unwrap_or_else(|e| e.into_inner());
        let track = &mut device.tracks[mix as usize];
        if now.0 != volume {
            track.set_volume(decibels(volume), within(25));
        }
        if now.1 != waits {
            if waits {
                track.pause(within(40));
            } else {
                track.resume(within(40));
            }
        }
        *now = (volume, waits);
    }
}
