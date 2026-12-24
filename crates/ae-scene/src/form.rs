//! What an object with a shape looks like, for everybody who does not draw.

use std::path::{Path, PathBuf};

use ae_ecs::prelude::*;

use crate::Settings;

/// The form of an entity that has a [shape](crate::SHAPE). Those that are no model are about one
/// metre large, before the scale of the entity.
#[derive(Component, Clone, Debug, PartialEq, Eq, Hash)]
pub enum Form {
    /// A cube with sides of 1 m.
    Box,
    /// 1 m wide.
    Ball,
    /// 1 m wide and high.
    Cylinder,
    /// 1 m wide and high.
    Cone,
    /// 1 m wide and 2 m high.
    Capsule,
    /// 1 m wide and long, and flat.
    Plane,
    /// The triangles of a glTF file.
    Model(PathBuf),
}

impl Form {
    pub(crate) const NAMES: &[&str] = &[
        "Box", "Ball", "Cylinder", "Cone", "Capsule", "Plane", "Model",
    ];

    /// Whether its triangles are in a file.
    pub fn is_model(&self) -> bool {
        matches!(self, Self::Model(_))
    }

    /// The form that a [shape](crate::SHAPE) is set to. `folder` is where paths begin. Nothing
    /// for a model without a file.
    pub fn read(set: &Settings<'_>, folder: &Path) -> Option<Self> {
        Some(match set.choice("form") {
            "Ball" => Self::Ball,
            "Cylinder" => Self::Cylinder,
            "Cone" => Self::Cone,
            "Capsule" => Self::Capsule,
            "Plane" => Self::Plane,
            "Model" => match set.text("model") {
                "" => return None,
                file => Self::Model(folder.join(file)),
            },
            _ => Self::Box,
        })
    }
}
