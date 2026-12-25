//! Plants as a part of a scene.

use std::path::Path;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property, Shown};

use crate::Garden;

/// The key of the part for plants.
pub const PLANTS: &str = "plants";

/// Shows the plants of a folder. A world has one garden, so only the first of several counts.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct PlantsFile(
    /// Its file `kinds.aplants`, by its path in the project.
    pub String,
);

/// The garden that is there now. It comes from a gem that got it when the program began, or from
/// the first [`PlantsFile`].
#[derive(Resource, Clone, Debug, Default)]
pub struct ShownPlants {
    /// The garden.
    pub garden: Option<Garden>,
    /// The entity with the [`PlantsFile`].
    pub entity: Option<Entity>,
}

const PROPERTIES: &[Property] = &[Property::new(
    "file",
    "File",
    "The file kinds.aplants in the folder of the plants. The mode Vegetation makes new ones.",
    Holds::File(&["aplants"]),
)];

/// Adds the part. The gems for plants do this themselves; it can be done twice.
pub fn add_plants_part(app: &mut App) {
    app.init_resource::<ShownPlants>();
    app.add_part(PartKind::new(
        PLANTS,
        "Plants",
        "Plants and rocks by the million, painted or grown by rules.",
        PROPERTIES,
        |set| PlantsFile(set.text("file").to_owned()),
    ));
}

/// Opens the garden of the scene when it is another one.
pub fn follow_plants(
    files: Query<(Entity, Ref<PlantsFile>)>,
    scene: Option<Res<Shown>>,
    mut shown: ResMut<ShownPlants>,
) {
    let first = files.iter().min_by_key(|(entity, _)| *entity);
    let Some((entity, file)) = first else {
        if shown.entity.is_some() {
            *shown = ShownPlants::default();
        }
        return;
    };
    if shown.entity == Some(entity) && !file.is_changed() {
        return;
    }
    let folder = scene.map(|s| s.folder().to_owned()).unwrap_or_default();
    let path = folder.join(&file.0);
    let path = path.parent().filter(|_| !file.0.is_empty());
    let is_open = |path: &Path| shown.garden.as_ref().is_some_and(|g| g.folder() == path);
    if shown.entity == Some(entity) && path.is_some_and(is_open) {
        return;
    }
    let garden = path.and_then(|path| {
        let opened = Garden::open(path);
        opened
            .inspect_err(|error| log::error!(file = file.0, %error, "cannot open plants"))
            .ok()
    });
    *shown = ShownPlants {
        garden,
        entity: Some(entity),
    };
}
