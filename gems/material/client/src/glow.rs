//! The part of a scene that gives bright things a soft glow.

use astra_engine_client::prelude::*;
use astra_engine_client::render;
use astra_engine_client::scene::{AddPart, Holds, PartKind, Property};

/// The key of the part of a scene that lets bright things glow.
pub const GLOW: &str = "glow";

/// Bright things have a soft glow, as in a camera, while something with this is in the world. The
/// largest one counts. It sets [`Look::glow`](render::Look::glow).
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct Glow(pub f32);

const PROPERTIES: &[Property] = &[Property::new(
    "strength",
    "Strength",
    "How much of the light is scattered. 0.05 is a good camera, and 0.2 is a dream.",
    Holds::Number {
        default: 0.05,
        range: (0.0, 1.0),
        unit: "",
    },
)];

pub(crate) fn add(app: &mut App) {
    app.add_part(PartKind::new(
        GLOW,
        "Glow",
        "Bright things have a soft glow, in the whole picture.",
        PROPERTIES,
        |set| Glow(set.number("strength")),
    ));
}

/// Leaves the look alone if there has never been one, as a game can set it without this.
pub(crate) fn shine(
    all: Query<&Glow>,
    new: Query<(), Changed<Glow>>,
    mut gone: RemovedComponents<Glow>,
    look: Option<ResMut<render::Look>>,
) {
    if gone.read().count() == 0 && new.is_empty() {
        return;
    }
    if let Some(mut look) = look {
        look.glow = all.iter().map(|glow| glow.0).fold(0.0, f32::max);
    }
}
