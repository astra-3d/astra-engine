//! How things are to be seen, as plain data.
//!
//! # Owns
//!
//! The components that say where the picture is taken from, what shines, what is hidden and what
//! moves smoothly.
//!
//! # Does not own
//!
//! Drawing. The renderer reads these. A server has them too, where they do nothing, so that a
//! scene and its scripts are the same on both sides.

mod lamp;
mod smooth;
mod view;
mod watch;

pub use lamp::{PointLight, SpotLight};
pub use smooth::{Hidden, Remember, Smooth};
pub use view::{Camera, Elsewhere, Sun};
pub use watch::{Watched, Watching};
