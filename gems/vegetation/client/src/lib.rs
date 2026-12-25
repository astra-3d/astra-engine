//! Draws the plants of a garden around the camera. See `ae-gem-vegetation` for what they are.
//!
//! ```no_run
//! use ae_gem_vegetation_client::VegetationGem;
//! use astra_engine_client::prelude::*;
//!
//! let mut app = App::new();
//! app.add_gem(VegetationGem::default());
//! ```
//!
//! Threads find out which plants stand in the cells around the camera, near ones first. No plant
//! is an entity: the renderer gets whole cells at once, and gives each plant fewer triangles the
//! further away it is. Plants get smaller towards the [`reach`](PlantKind::reach) of their kind and
//! are gone there, so nobody sees a cell come or go.
//!
//! # Network
//!
//! Nothing here is sent. Every computer gets the same plants from the same files.

#[cfg(doctest)]
#[doc = include_str!("../../../../docs/manual/vegetation.md")]
mod manual {}

mod around;
mod work;

pub use ae_gem_vegetation::*;
pub use around::Vegetation;
use astra_engine_client::prelude::*;
use astra_engine_client::render::{RenderSet, Unfinished};

/// Draws plants around the camera.
#[derive(Clone, Debug)]
pub struct VegetationGem {
    /// The plants. Without any, they are those of the scene, from its part [`PLANTS`].
    pub garden: Option<Garden>,
}

impl VegetationGem {
    /// Plants that are there from the beginning. Their models are looked for in the folder of the
    /// scene, or the current one without a scene.
    pub fn new(garden: Garden) -> Self {
        Self {
            garden: Some(garden),
        }
    }
}

impl Default for VegetationGem {
    /// The plants of the scene.
    fn default() -> Self {
        Self { garden: None }
    }
}

impl Gem for VegetationGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        add_plants_part(app);
        if let Some(garden) = &self.garden {
            app.insert_resource(ShownPlants {
                garden: Some(garden.clone()),
                entity: None,
            });
        }
        app.init_resource::<Unfinished>()
            .init_resource::<Vegetation>()
            .init_resource::<ae_gem_terrain::ShownLand>()
            .add_systems(
                Render,
                follow_plants
                    .after(ae_gem_terrain::follow_land)
                    .before(RenderSet::Prepare),
            )
            .add_systems(Render, around::grow.in_set(RenderSet::Prepare));
    }
}
