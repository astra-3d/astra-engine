//! Materials on things in scenes, and for scripts.

use std::collections::BTreeMap;

use astra_engine_client::prelude::*;
use astra_engine_client::render::MaterialId;
use astra_engine_client::scene::{AddPart, Holds, PartKind, Property, Settings, Value as Setting};

use crate::paint::Coated;
use crate::{Materials, Value};

/// The key of the part for materials.
pub const MATERIAL: &str = "material";

/// The materials of an entity with a [`MeshInstance`], in place of those of its mesh. They go with
/// the component.
#[derive(Component, Clone, Debug, Default, PartialEq)]
#[require(Worn)]
pub struct Wears {
    /// The file for all of it, by its path in the project. Without one, it keeps its own.
    pub file: String,
    /// Files for single parts of the mesh, in their order. An empty one is as [`file`](Self::file).
    pub parts: Vec<String>,
}

/// Values that an entity has for itself, by the names of parameters. Colours are linear.
#[derive(Component, Clone, Debug, Default, PartialEq)]
pub struct OwnValues(pub BTreeMap<String, Value>);

/// What was done for an entity.
#[derive(Component, Clone, Debug, Default)]
pub(crate) struct Worn {
    /// The mesh that it had, and the one that it got.
    meshes: Option<(MeshId, MeshId)>,
    own: Vec<MaterialId>,
}

/// Materials for [`Me`].
pub trait Painted {
    /// Gives the object another material: `me.wear("materials/gold.amaterial")`.
    fn wear(&mut self, file: &str);
    /// Sets a parameter of its material, only for this object: `me.set_material("Glow", 2.0)`.
    /// Colours are linear red, green and blue. This can be done in every picture.
    fn set_material(&mut self, name: &str, value: impl Into<Value>);
}

impl Painted for Me<'_> {
    fn wear(&mut self, file: &str) {
        let wears = Wears {
            file: file.to_owned(),
            parts: Vec::new(),
        };
        let me = self.entity();
        if let Some(mut now) = self.get_mut::<Wears>() {
            now.set_if_neq(wears);
        } else {
            self.world().entity_mut(me).insert(wears);
        }
    }

    fn set_material(&mut self, name: &str, value: impl Into<Value>) {
        let value = value.into();
        let me = self.entity();
        if let Some(mut own) = self.get_mut::<OwnValues>() {
            if own.0.get(name) == Some(&value) {
                return;
            }
            if let Some(old) = own.0.get_mut(name) {
                *old = value;
            } else {
                own.0.insert(name.to_owned(), value);
            }
        } else {
            let own = OwnValues(BTreeMap::from([(name.to_owned(), value)]));
            self.world().entity_mut(me).insert(own);
        }
    }
}

impl From<f32> for Value {
    fn from(number: f32) -> Self {
        Self::Number(number)
    }
}

impl From<[f32; 3]> for Value {
    fn from(all: [f32; 3]) -> Self {
        Self::Numbers(all.to_vec())
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Self {
        Self::Text(text.to_owned())
    }
}

type Dressed<'a> = (
    &'a mut MeshInstance,
    Ref<'a, Wears>,
    Option<&'a OwnValues>,
    Option<&'a Coated>,
    &'a mut Worn,
);

type IsNew = Or<(
    Changed<MeshInstance>,
    Changed<Wears>,
    Changed<OwnValues>,
    Changed<Coated>,
)>;

pub(crate) fn wear(
    mut scene: ResMut<Scene>,
    mut materials: ResMut<Materials>,
    mut all: Query<Dressed<'_>, IsNew>,
) {
    let none = OwnValues::default();
    for (mut mesh, wears, own, coated, mut worn) in &mut all {
        let paint = coated.map_or(0, |coated| coated.material.word());
        let own = own.unwrap_or(&none);
        let is_same = worn.meshes.is_some_and(|(_, shown)| shown == mesh.0);
        if is_same
            && !wears.is_changed()
            && (!own.0.is_empty() || paint != 0)
            && !worn.own.is_empty()
        {
            for material in &worn.own {
                materials.change_own(&mut scene, *material, &own.0, paint);
            }
            continue;
        }
        let before = match worn.meshes {
            Some((before, _)) if is_same => before,
            _ => mesh.0,
        };
        materials.give_back(worn.own.drain(..));
        // Parts with the same file have the same material.
        let mut made: Vec<(&str, MaterialId)> = Vec::new();
        let mut is_other = false;
        let mut looks = scene.materials(before);
        for (i, look) in looks.iter_mut().enumerate() {
            let part = wears.parts.get(i).filter(|file| !file.is_empty());
            let file = part.unwrap_or(&wears.file).as_str();
            if file.is_empty() {
                continue;
            }
            is_other = true;
            if let Some((_, known)) = made.iter().find(|(name, _)| *name == file) {
                *look = *known;
                continue;
            }
            *look = if own.0.is_empty() && paint == 0 {
                materials.shared(&mut scene, file)
            } else {
                let look = materials.own(&mut scene, file, &own.0, paint);
                worn.own.push(look);
                look
            };
            made.push((file, *look));
        }
        let shown = if is_other {
            materials.dress(&mut scene, before, looks)
        } else {
            before
        };
        worn.meshes = Some((before, shown));
        if mesh.0 != shown {
            mesh.0 = shown;
        }
    }
}

/// Gives the mesh back that was there before.
fn take_off(
    gone: On<Remove<Wears>>,
    mut all: Query<(&mut Worn, Option<&MeshInstance>)>,
    mut materials: ResMut<Materials>,
    mut commands: Commands,
) {
    let Ok((mut worn, mesh)) = all.get_mut(gone.entity) else {
        return;
    };
    let worn = std::mem::take(&mut *worn);
    materials.give_back(worn.own);
    if let (Some((before, shown)), Some(mesh)) = (worn.meshes, mesh)
        && mesh.0 == shown
        && before != shown
    {
        commands
            .entity(gone.entity)
            .try_insert(MeshInstance(before));
    }
}

const FILES: Holds = Holds::File(&["amaterial"]);

const PROPERTIES: &[Property] = &[
    Property::new(
        "file",
        "File",
        "The material for all of it. Without one, only the parts below change.",
        FILES,
    ),
    Property::new(
        "parts",
        "Single parts",
        "Materials for the parts of a model, in their order. An empty one is as above.",
        Holds::List {
            of: &[Property::new(
                Settings::ITEM,
                "File",
                "The material of this part.",
                FILES,
            )],
            default: &[] as &[Setting],
        },
    ),
];

pub(crate) fn add(app: &mut App) {
    app.add_part(PartKind::new(
        MATERIAL,
        "Material",
        "What its surface looks like, made of nodes.",
        PROPERTIES,
        |set| Wears {
            file: set.text("file").to_owned(),
            parts: (set.list("parts"))
                .map(|part| part.text(Settings::ITEM).to_owned())
                .collect(),
        },
    ));
    app.world_mut().add_observer(take_off);
}
