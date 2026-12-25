//! Land as a part of a scene.

use std::path::Path;

use astra_engine::prelude::*;
use astra_engine::scene::{AddPart, Holds, PartKind, Property, Shown};

use crate::Land;

/// The key of the part for land.
pub const LAND: &str = "land";

/// Shows land from a folder. A world has one land, so only the first of several counts. It lies
/// where its files say, and not where the entity is.
#[derive(Component, Clone, Debug, Default, PartialEq, Eq)]
pub struct LandFile {
    /// Its file `land.index`, by its path in the project.
    pub file: String,
    /// The file of its material, or nothing for plain colours.
    pub material: String,
}

/// The land that is there now, for whoever draws it or makes it solid. It comes from a gem that
/// got it when the program began, or from the first [`LandFile`].
#[derive(Resource, Clone, Debug, Default)]
pub struct ShownLand {
    /// The land.
    pub land: Option<Land>,
    /// The entity with the [`LandFile`].
    pub entity: Option<Entity>,
}

impl ShownLand {
    /// Whether another land has come, or none is there any more.
    pub fn is_other(&self, before: Option<&Land>) -> bool {
        match (&self.land, before) {
            (Some(a), Some(b)) => !a.is_same(b),
            (None, None) => false,
            _ => true,
        }
    }
}

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "The file land.index in the folder of the land. The mode Terrain makes new ones.",
        Holds::File(&["index"]),
    ),
    Property::new(
        "material",
        "Material",
        "What the ground looks like. Without one, each layer has a plain colour.",
        Holds::File(&["amaterial"]),
    ),
];

/// Adds the part, and opens the land of a scene. The gems that draw land or make it solid do this
/// themselves; it can be done twice.
pub fn add_land_part(app: &mut App) {
    app.init_resource::<ShownLand>();
    app.add_part(PartKind::new(
        LAND,
        "Land",
        "Ground without an edge, made of heights.",
        PROPERTIES,
        |set| LandFile {
            file: set.text("file").to_owned(),
            material: set.text("material").to_owned(),
        },
    ));
}

/// Opens the land of the scene when it is another one.
pub fn follow_land(
    files: Query<(Entity, Ref<LandFile>)>,
    scene: Option<Res<Shown>>,
    mut shown: ResMut<ShownLand>,
) {
    let first = files.iter().min_by_key(|(entity, _)| *entity);
    let Some((entity, file)) = first else {
        if shown.entity.is_some() {
            *shown = ShownLand::default();
        }
        return;
    };
    if shown.entity == Some(entity) && !file.is_changed() {
        return;
    }
    let folder = scene.map(|s| s.folder().to_owned()).unwrap_or_default();
    let path = folder.join(&file.file);
    let path = path.parent().filter(|_| !file.file.is_empty());
    let is_open = |path: &Path| shown.land.as_ref().is_some_and(|l| l.folder() == path);
    if shown.entity == Some(entity) && path.is_some_and(is_open) {
        return;
    }
    let land = path.and_then(|path| {
        let opened = Land::open(path);
        opened
            .inspect_err(|error| log::error!(file = file.file, %error, "cannot open land"))
            .ok()
    });
    *shown = ShownLand {
        land,
        entity: Some(entity),
    };
}
