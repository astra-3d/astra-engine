//! The small world in which a material is tried.

use ae_editor::{Desk, Eye, Preview};
use ae_gem_material_client::MATERIAL;
use astra_engine_client::prelude::Vec3;
use astra_engine_client::scene::{Part, Place, SceneFile, Value};

/// Shapes that need no file.
pub const FORMS: [&str; 5] = ["Ball", "Box", "Cylinder", "Cone", "Plane"];

pub fn preview(desk: Desk) -> Preview {
    let preview = Preview::new(desk, SceneFile::default(), |_| {});
    preview.set_eye(Eye {
        yaw: 0.6,
        pitch: 0.35,
        ..Eye::framing([Vec3::splat(-0.42), Vec3::splat(0.42)])
    });
    preview
}

/// A shape, or the model of a file, in a material.
pub fn scene(shape: &str, material: Option<&str>) -> SceneFile {
    let text = |text: &str| Value::Text(text.into());
    let mut scene = SceneFile::default();
    let form = if FORMS.contains(&shape) {
        Part::new("shape").with("form", text(shape))
    } else {
        Part::new("shape")
            .with("form", text("Model"))
            .with("model", text(shape))
    };
    let mut parts = vec![form];
    if let Some(material) = material {
        parts.push(Part::new(MATERIAL).with("file", text(material)));
    }
    scene.add("Thing", None, parts);
    let sun = Part::new("sun")
        .with("strength", Value::Number(1.5))
        .with("sky", Value::Vector([0.4, 0.46, 0.55]));
    let sun = scene.add("Sun", None, vec![sun]);
    if let Some(sun) = scene.get_mut(sun) {
        sun.place = Place {
            rotation: [-42.0, 65.0, 0.0],
            ..Place::default()
        };
    }
    scene
}
