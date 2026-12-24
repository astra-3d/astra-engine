//! Sounds at places in the world, music, and how loud everything is.
//!
//! An object with a [`Speaker`] makes a sound as long as it is there: a fire, a radio, an engine.
//! Scripts play everything else with [`Audible`]:
//!
//! ```
//! use ae_gem_audio_client::{Audible, Mix, Sound};
//! use astra_engine_client::prelude::*;
//!
//! script! {
//!     /// Clicks when something hits it.
//!     struct Crate {}
//! }
//! impl Script for Crate {
//!     fn start(&mut self, me: &mut Me) {
//!         me.play_music("sounds/theme.ogg");
//!         me.set_volume(Mix::Music, 0.5);
//!     }
//!     fn on_collision_enter(&mut self, me: &mut Me, hit: &Collision) {
//!         let loud = (hit.speed / 5.0).min(1.0);
//!         me.play_sound(Sound::new("sounds/knock.wav").volume(loud).varies(0.1));
//!     }
//! }
//! ```
//!
//! WAV, OGG, FLAC and MP3 files can be played. Small ones are read once in the background, and
//! those of more than a megabyte while they play.
//!
//! # Many sounds
//!
//! Thousands of things can make sounds at the same time. Only the [loudest](Volumes::most) where
//! the camera is are really mixed. The others go on unheard, and are at the right place when
//! somebody comes near. `cargo bench -p ae-gem-audio-client` measures it.
//!
//! # Limits
//!
//! Walls do not make sounds quieter, rooms have no echo, and the pitch of what drives by does not
//! change. Without loudspeakers everything goes on in silence.
//!
//! # Network
//!
//! Nothing here is sent. Each player hears what happens in their own world.

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/sound.md")]
mod manual {}

mod audible;
mod library;
mod output;
mod sound;
mod voices;

use astra_engine_client::app::{Resume, Suspend};
use astra_engine_client::prelude::*;
use astra_engine_client::script::Late;

pub use audible::Audible;
pub use sound::{ENDINGS, Mix, Playing, SOUND, Sound, SoundPath, Speaker};
pub use voices::Volumes;

/// Lets a game be heard.
#[derive(Clone, Copy, Debug, Default)]
pub struct AudioClientGem {
    is_silent: bool,
}

impl AudioClientGem {
    /// Everything happens as usual, but nothing is heard. For tests and for taking pictures.
    pub fn silent() -> Self {
        Self { is_silent: true }
    }
}

/// How many sounds go on, and how many of them are heard.
pub fn count(world: &World) -> [usize; 2] {
    let voices = world.get_resource::<voices::Voices>();
    voices.map_or([0; 2], |v| [v.all.len(), v.count_heard()])
}

impl Gem for AudioClientGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        sound::add(app);
        app.init_resource::<Volumes>()
            .init_resource::<voices::Voices>()
            .init_resource::<library::Library>()
            .insert_resource(output::Output::new(self.is_silent))
            .add_systems(Update, (voices::begin, voices::mix).chain().after(Late))
            .add_systems(Suspend, voices::hold)
            .add_systems(Resume, voices::go_on);
    }
}
