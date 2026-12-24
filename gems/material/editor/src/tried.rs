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

/// A shape, or the model of a file, in a material. With something behind it, if it can be seen.
pub fn scene(shape: &str, material: Option<&str>, is_clear: bool) -> SceneFile {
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
    if is_clear {
        for (i, color) in [[0.85, 0.3, 0.12], [0.9, 0.85, 0.75], [0.1, 0.45, 0.5]]
            .into_iter()
            .enumerate()
        {
            let post = Part::new("shape")
                .with("form", text("Cylinder"))
                .with("color", Value::Vector(color));
            let post = scene.add("Post", None, vec![post]);
            if let Some(post) = scene.get_mut(post) {
                // In a row across the first look.
                let along = i as f32 - 1.0;
                post.place = Place {
                    position: [along * 0.34 - 0.55, 0.0, -0.8 - along * 0.23],
                    scale: [0.16, 1.6, 0.16],
                    ..Place::default()
                };
            }
        }
    }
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
