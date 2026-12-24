//! The parts that come with the engine.

use ae_app::App;
use ae_ecs::prelude::*;
use ae_render::{Camera, PointLight, SpotLight};

use crate::pool::{self, Form};
use crate::{AddPart, Holds, PartKind, Property, linear};

/// The key of the part that has a shape.
pub const SHAPE: &str = "shape";
/// The key of the part that shines from its place.
pub const LIGHT: &str = "light";
/// The key of the part that is the sun.
pub const SUN: &str = "sun";
/// The key of the part that takes the picture.
pub const CAMERA: &str = "camera";

const BUILT: &[&str] = &["Box", "Ball", "Cylinder", "Cone", "Capsule", "Plane"];

const SHAPE_PROPERTIES: &[Property] = &[
    Property::new(
        "form",
        "Form",
        "What it looks like.",
        Holds::Choice(Form::NAMES),
    ),
    Property::new(
        "model",
        "Model",
        "A glTF file of the project.",
        Holds::File(&["glb", "gltf"]),
    )
    .only("form", &["Model"]),
    Property::new(
        "lod",
        "LOD",
        "What is drawn when it is small in the picture. Automatic takes the LODs in the file, and \
         if it has none, the engine makes them. Seamless has no LODs: triangles become fewer one \
         by one, so that nobody sees a change. It is for rocks, buildings and other solid things \
         with very many triangles, not for leaves or for models with bones. Off always draws all \
         triangles.",
        Holds::Choice(pool::LODS),
    )
    .only("form", &["Model"]),
    Property::new(
        "color",
        "Color",
        "The colour of its surface.",
        Holds::Color([0.8, 0.8, 0.8]),
    )
    .only("form", BUILT),
    Property::number(
        "roughness",
        "Roughness",
        "0 is a mirror, and 1 is dull.",
        0.6,
        (0.0, 1.0),
        "",
    )
    .only("form", BUILT),
    Property::number(
        "metal",
        "Metal",
        "1 for bare metal, 0 for everything else.",
        0.0,
        (0.0, 1.0),
        "",
    )
    .only("form", BUILT),
];

const LIGHT_PROPERTIES: &[Property] = &[
    Property::new(
        "shines",
        "Shines",
        "To all sides like a lamp, or in a cone like a torch.",
        Holds::Choice(&["All around", "In a cone"]),
    ),
    Property::new(
        "color",
        "Color",
        "The colour of the light.",
        Holds::Color([1.0, 0.9, 0.76]),
    ),
    Property::number(
        "strength",
        "Strength",
        "How bright it is at a distance of one metre. A lantern has 0.3, a street lamp 2 to 5.",
        3.0,
        (0.0, 10_000.0),
        "",
    ),
    Property::number(
        "range",
        "Range",
        "Where the light ends. Lamps with a short range are cheaper.",
        20.0,
        (0.1, 10_000.0),
        "m",
    ),
    Property::number(
        "radius",
        "Radius",
        "The size of what shines. Shine on smooth surfaces gets this wide.",
        0.1,
        (0.001, 100.0),
        "m",
    ),
    Property::number(
        "inner",
        "Bright angle",
        "From the middle of the cone up to where it is fully bright.",
        20.0,
        (0.0, 89.0),
        "°",
    )
    .only("shines", &["In a cone"]),
    Property::number(
        "outer",
        "Outer angle",
        "From the middle of the cone up to where it is dark.",
        35.0,
        (1.0, 90.0),
        "°",
    )
    .only("shines", &["In a cone"]),
];

const SUN_PROPERTIES: &[Property] = &[
    Property::new(
        "color",
        "Color",
        "The colour of the sun. A gem with a sky sets it by itself.",
        Holds::Color([1.0, 0.98, 0.94]),
    ),
    Property::number(
        "strength",
        "Strength",
        "With 1, a white surface that faces the sun is white.",
        1.0,
        (0.0, 20.0),
        "",
    ),
    Property::new(
        "sky",
        "Sky light",
        "Light that comes from everywhere.",
        Holds::Color([0.35, 0.4, 0.46]),
    ),
];

const CAMERA_PROPERTIES: &[Property] = &[
    Property::number(
        "view",
        "Field of view",
        "The angle between the bottom and the top of the picture.",
        45.0,
        (1.0, 170.0),
        "°",
    ),
    Property::number(
        "near",
        "Near",
        "Anything closer is not drawn.",
        0.1,
        (0.001, 100.0),
        "m",
    ),
];

/// Part of a scene that is its sun. It shines along the negative z axis, as a camera looks.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub(crate) struct SunPart {
    pub color: [f32; 3],
    pub sky: [f32; 3],
}

pub(crate) fn add(app: &mut App) {
    app.add_part(PartKind::with(
        SHAPE,
        "Shape",
        "Gives it a form that is seen.",
        SHAPE_PROPERTIES,
        pool::dress,
        pool::undress,
    ));
    app.add_part(PartKind::with(
        LIGHT,
        "Light",
        "Shines from its place.",
        LIGHT_PROPERTIES,
        |world, entity, set, _| {
            let (color, strength) = (linear(set.color("color")), set.number("strength"));
            let (range, radius) = (set.number("range"), set.number("radius"));
            let mut entity = world.entity_mut(entity);
            entity.remove::<(PointLight, SpotLight)>();
            if set.choice("shines") == "In a cone" {
                let outer = set.number("outer");
                entity.insert(SpotLight {
                    color,
                    strength,
                    range,
                    radius,
                    inner: set.number("inner").min(outer).to_radians(),
                    outer: outer.to_radians(),
                });
            } else {
                entity.insert(PointLight {
                    color,
                    strength,
                    range,
                    radius,
                });
            }
        },
        |world, entity| {
            world.entity_mut(entity).remove::<(PointLight, SpotLight)>();
        },
    ));
    app.add_part(PartKind::new(
        SUN,
        "Sun",
        "Lights the whole world, from the direction in which it is turned.",
        SUN_PROPERTIES,
        |set| {
            let strength = set.number("strength");
            SunPart {
                color: linear(set.color("color")).map(|v| v * strength),
                sky: linear(set.color("sky")),
            }
        },
    ));
    app.add_part(PartKind::new(
        CAMERA,
        "Camera",
        "Takes the picture of the game. The first one in the scene counts.",
        CAMERA_PROPERTIES,
        |set| Camera {
            fov_y: set.number("view").to_radians(),
            near: set.number("near"),
        },
    ));
}
