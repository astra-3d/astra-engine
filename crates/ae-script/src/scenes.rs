//! From one scene to the next, and several at the same time.

use std::sync::Arc;

use ae_core::log;
use ae_ecs::prelude::*;
use ae_scene::{Opened, SceneFile, Shown};
use ae_world::glam::Vec3;
use ae_world::{Position, Sector};

use crate::Me;
use crate::run::{Next, NextScene};

/// Said to everybody when another scene was opened, or the same one from its beginning, for
/// [`Me::listen`]. Only those that are [kept](Me::keep) are there to hear it. It has the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SceneOpened(pub String);

impl Me<'_> {
    /// Shows another scene of the project, such as `"scenes/cave.ascene"`, once all scripts have
    /// run. Everything of this one goes that is not [kept](Self::keep), and the game has its
    /// usual speed. If it is still being [read](Self::load_scene), it opens when that is done.
    pub fn open_scene(&mut self, path: &str) {
        self.world().resource_mut::<NextScene>().0 = Some(Next::Other(path.into()));
    }

    /// Begins the scene from its start.
    pub fn restart_scene(&mut self) {
        self.world().resource_mut::<NextScene>().0 = Some(Next::Again);
    }

    /// The path of the scene that was opened last. Empty if it is not known, as in a test.
    pub fn scene(&self) -> &str {
        self.resource::<Opened>().map_or("", |o| &o.0)
    }

    /// Reads another scene of the project with its models while the game goes on, so that
    /// [`open_scene`](Self::open_scene) or [`add_scene`](Self::add_scene) need not wait for the
    /// disk. In [steps](Self::steps), `it.load_scene(path).await` also waits for it.
    pub fn load_scene(&mut self, path: &str) {
        ae_scene::load(self.world(), path);
    }

    /// How much of a scene was read since [`load_scene`](Self::load_scene), from 0 to 1, for a
    /// bar. Nothing if nobody has asked for it, if it was opened since then, or if it cannot be
    /// used.
    pub fn scene_loaded(&self, path: &str) -> Option<f32> {
        ae_scene::loaded(self.peek(), path)
    }

    /// Puts another scene into this one, with its middle at a place: a house of which one goes
    /// into the rooms, or the next piece of a world. Its cameras and suns are left out.
    ///
    /// What it gives stands for all of it: `me.other(cave).destroy()` takes everything away that
    /// came with it. Nothing if the scene cannot be used.
    pub fn add_scene(&mut self, path: &str, position: Vec3) -> Option<Entity> {
        let world = self.world();
        let file = ae_scene::take_loaded(world, path).map_or_else(
            || {
                let shown = world.get_resource_or_init::<Shown>();
                SceneFile::read(shown.folder().join(path)).map(Arc::new)
            },
            Ok,
        );
        let file = file.inspect_err(|error| log::error!(scene = path, "{error}"));
        let at = Position::new(Sector::ORIGIN, position);
        Some(ae_scene::add_scene(world, path, &*file.ok()?, at))
    }

    /// Lets the object stay when another scene is opened, with everything inside of it, such as
    /// the hero with all that they carry, or music.
    ///
    /// The first scene has it again when somebody comes back there. So there is only one of each
    /// name: if another one is kept already, this one is destroyed, and the answer is false.
    ///
    /// ```
    /// use ae_script::{Me, SceneOpened, Script, script};
    ///
    /// script! {
    ///     /// Counts the rooms that were seen.
    ///     pub struct Journey {
    ///         rooms: u32,
    ///     }
    /// }
    ///
    /// impl Script for Journey {
    ///     fn start(&mut self, me: &mut Me) {
    ///         if me.keep() {
    ///             me.listen(|own: &mut Self, _, _: &SceneOpened| own.rooms += 1);
    ///         }
    ///     }
    /// }
    /// ```
    pub fn keep(&mut self) -> bool {
        let entity = self.entity();
        let is_only = ae_scene::keep(self.world(), entity);
        if !is_only {
            self.destroy();
        }
        is_only
    }
}
