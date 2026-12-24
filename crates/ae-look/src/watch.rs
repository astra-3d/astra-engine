//! Whether something is in the picture.

use ae_ecs::prelude::*;

/// On an entity of which somebody wants to know whether it is in the picture. The renderer
/// answers in each frame, for its own mesh and not for what is inside of it.
#[derive(Component, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    /// Whether any part of it may be in the picture. It changes only when that does.
    pub is_seen: bool,
}

/// There is a renderer that answers for [`Watched`]. A server has none.
#[derive(Resource, Clone, Copy, Debug, Default)]
pub struct Watching;
