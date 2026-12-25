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

/// The code in the manual has to work.
#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/terrain.md")]
mod manual {}

mod draw;
mod load;
mod select;
mod stream;

pub use ae_gem_terrain::*;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{Grounds, Hit, MaterialId, RenderSet, SceneStartup, Unfinished};
pub use stream::Terrain;

/// Draws land around the camera.
#[derive(Clone, Debug)]
pub struct TerrainGem {
    /// The land. Without one, it is that of the scene, from its part [`LAND`].
    pub land: Option<Land>,
    /// The colour of each of the [`LAYERS`]: linear red, green and blue.
    pub colors: [[f32; 3]; LAYERS.len()],
}

impl TerrainGem {
    /// Land in natural colours.
    pub fn new(land: Land) -> Self {
        Self {
            land: Some(land),
            ..Self::default()
        }
    }
}

impl Default for TerrainGem {
    /// The land of the scene, in natural colours.
    fn default() -> Self {
        Self {
            land: None,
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
        add_land_part(app);
        if let Some(land) = &self.land {
            app.insert_resource(ShownLand {
                land: Some(land.clone()),
                entity: None,
            });
        }
        let mut grounds = Grounds::default();
        if let Some(before) = app.world_mut().remove_resource::<Grounds>() {
            grounds = before;
        }
        grounds.add(cast);
        app.insert_resource(grounds)
            .init_resource::<Unfinished>()
            .insert_resource(Relief::new(Scale::for_range(0.0, 1.0)))
            .insert_resource(Settings(self.clone()))
            .init_resource::<WetGround>()
            .init_resource::<LandMaterial>()
            .add_systems(RenderStartup, start.after(SceneStartup))
            .add_systems(Render, follow_land.before(RenderSet::Prepare))
            .add_systems(Render, stream::stream.in_set(RenderSet::Prepare));
        #[cfg(feature = "material")]
        app.add_systems(Render, dress.after(follow_land).before(RenderSet::Prepare));
    }
}

/// Where a ray meets the land, for the pointer.
fn cast(world: &World, from: Position, direction: Vec3, reach: f32) -> Option<Hit> {
    let entity = world.resource::<ShownLand>().entity?;
    let place = world.resource::<Relief>().cast(from, direction, reach)?;
    let distance = (place - from).length();
    Some(Hit { entity, distance })
}

/// Gives the land the material that its part names.
#[cfg(feature = "material")]
fn dress(
    shown: Res<ShownLand>,
    files: Query<Ref<LandFile>>,
    scene: Option<Res<astra_engine_client::scene::Shown>>,
    materials: Option<ResMut<ae_gem_material_client::Materials>>,
    drawn: Option<ResMut<Scene>>,
    mut material: ResMut<LandMaterial>,
) {
    let file = shown.entity.and_then(|entity| files.get(entity).ok());
    let (Some(file), Some(mut materials), Some(mut drawn)) = (file, materials, drawn) else {
        return;
    };
    if !shown.is_changed() && !file.is_changed() {
        return;
    }
    if let Some(scene) = scene {
        materials.open(scene.folder());
    }
    let is_plain = file.material.is_empty();
    material.0 = (!is_plain).then(|| materials.shared(&mut drawn, &file.material));
}

fn start(mut commands: Commands, mut graph: ResMut<RenderGraph>) {
    draw::add_pass(&mut graph);
    commands.insert_resource(Terrain::default());
}
