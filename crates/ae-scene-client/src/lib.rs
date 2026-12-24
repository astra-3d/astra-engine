//! Draws the scenes of [`ae_scene`].
//!
//! # Owns
//!
//! The meshes of shapes and models. Everything else about a scene is in [`ae_scene`], which a server
//! uses alone.

mod pool;
mod shapes;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use ae_app::{App, Gem, GemInfo, gem_info};
use ae_scene::AddPart;

pub use pool::Meshes;

/// Lets an application use scene files, shows one when it starts, and draws its shapes. It takes the
/// place of the one in [`ae_scene`], which is for servers.
///
/// ```no_run
/// use ae_app::App;
/// use ae_scene_client::SceneFileGem;
///
/// App::new().add_gem(SceneFileGem::open("scenes/town.ascene"));
/// ```
#[derive(Clone, Debug, Default)]
pub struct SceneFileGem(ae_scene::SceneFileGem);

impl SceneFileGem {
    /// Shows a scene when the application starts. Files that it names are looked for in the
    /// folder in which the application runs.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        Self(ae_scene::SceneFileGem::open(path))
    }

    /// Looks for files in a folder.
    #[must_use]
    pub fn in_folder(self, folder: impl Into<PathBuf>) -> Self {
        Self(self.0.in_folder(folder))
    }
}

impl Gem for SceneFileGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        // A shape of the project's own counts more.
        let kinds = app.world().get_resource::<ae_scene::PartKinds>();
        if kinds.is_none_or(|k| k.get(ae_scene::SHAPE).is_none()) {
            let shape = ae_scene::shape(pool::dress, pool::undress);
            app.add_part(shape.read_ahead(pool::needs));
        }
        self.0.build(app);
    }
}
