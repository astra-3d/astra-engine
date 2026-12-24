//! Windows and input.
//!
//! # Owns
//!
//! The main window, and the loop that turns the system's events into frames and into [`Input`].
//!
//! # Does not own
//!
//! Drawing. A renderer takes the window from [`MainWindow`]. What input is belongs to
//! [`ae_input`], which servers have too.
//!
//! `winit` provides the windows, and `gilrs` the gamepads.

mod gamepad;
mod key;
mod pace;
mod runner;

pub use ae_input::{Gamepad, GamepadButton, Input, KeyCode, MouseButton, Stride, Typed};
pub use pace::Pace;
pub use runner::{MainWindow, WindowGem};
pub use winit;
