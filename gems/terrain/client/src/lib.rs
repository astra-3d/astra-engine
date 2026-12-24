//! Draws land, and loads it around the camera.
//!
//! ```no_run
//! use ae_gem_terrain_client::{Land, TerrainGem};
//! use astra_engine_client::prelude::*;
//!
//! fn main() -> std::io::Result<()> {
//!     let land = Land::open("assets/land")?;
//!     App::new()
//!         .add_gem(ClientGem::default())
//!         .add_gem(TerrainGem::new(land))
//!         .run();
//!     Ok(())
//! }
//! ```
//!
//! Coarse pages of a wide area load first and stay, so there is ground wherever the camera
//! goes. Finer pages replace them as they arrive. [`Relief`] has the heights of all pages
//! that are loaded, for picking.
//!
//! # Network
//!
//! Nothing here replicates or persists.

mod draw;
mod load;
mod select;
mod stream;

use std::sync::Mutex;

pub use ae_gem_terrain::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{LocalLights, MaterialId, RenderSet, SceneStartup, SunShade};
pub use stream::Terrain;

/// Draws land around the camera.
#[derive(Clone, Debug)]
pub struct TerrainGem {
    /// The land.
    pub land: Land,
    /// The colour of each of the [`LAYERS`]: linear red, green and blue.
    pub colors: [[f32; 3]; LAYERS.len()],
}

impl TerrainGem {
    /// Land in natural colours.
    pub fn new(land: Land) -> Self {
        Self {
            land,
            colors: [
                [0.12, 0.17, 0.05],
                [0.20, 0.18, 0.16],
                [0.48, 0.38, 0.24],
                [0.80, 0.84, 0.90],
                [0.04, 0.08, 0.03],
                [0.26, 0.22, 0.18],
                [0.22, 0.19, 0.15],
                [0.03, 0.09, 0.13],
            ],
        }
    }
}

/// Ground that is dark and shiny because waves have just been there.
///
/// This gem does not know any water, so the project says how high waves reach. By default
/// nothing is wet.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct WetGround {
    /// The height of the water at rest, in metres above 0.
    pub level: f32,
    /// How much higher the ground gets wet, in metres. With 0, none is wet.
    pub reach: f32,
}

/// The material of the land, in place of its plain colours. Its kind sees how much there is of each
/// of the [`LAYERS`] in `at.layers_1` and `at.layers_2`, and coordinates in metres.
///
/// With the gem for materials that is a file with the node "Land":
/// `materials.shared(&mut scene, "materials/land.amaterial")`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct LandMaterial(pub Option<MaterialId>);

#[derive(Resource)]
struct Settings(TerrainGem);

impl Gem for TerrainGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        app.insert_resource(Relief::new(self.land.scale()))
            .insert_resource(Settings(self.clone()))
            .init_resource::<WetGround>()
            .init_resource::<LandMaterial>()
            .add_systems(RenderStartup, start.after(SceneStartup))
            .add_systems(Render, stream::stream.in_set(RenderSet::Prepare));
    }
}

fn start(
    mut commands: Commands,
    settings: Res<Settings>,
    gpu: Res<Gpu>,
    shade: Res<SunShade>,
    lights: Res<LocalLights>,
    mut graph: ResMut<RenderGraph>,
) {
    let terrain = Terrain::new(&gpu, &settings.0.land);
    let drawing = draw::Drawing::new(&gpu, &shade, &lights, &terrain.pool, &settings.0);
    draw::add_pass(&mut graph, Mutex::new(drawing));
    commands.insert_resource(terrain);
}
