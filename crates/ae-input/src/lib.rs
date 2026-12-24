//! What the player presses and moves.
//!
//! # Owns
//!
//! [`Input`], the state of keyboard, mouse and gamepads, and the names of keys and buttons.
//!
//! # Does not own
//!
//! Devices. A window fills [`Input`] in, and so can a program that shows a game inside of
//! something else, or a test. On a server it stays empty, so that scripts run there too.

mod gamepad;
mod input;
mod key;

pub use gamepad::Gamepad;
pub use input::{Input, Stride, Typed};
pub use key::{GamepadButton, KeyCode, MouseButton};
