//! Windows and input.
//!
//! # Owns
//!
//! The main window, the state of keyboard and mouse, and the loop that turns the system's
//! events into frames.
//!
//! # Does not own
//!
//! Drawing. A renderer takes the window from [`MainWindow`].
//!
//! `winit` provides the windows. [`KeyCode`] and [`MouseButton`] are its types.

mod input;
mod runner;

pub use input::Input;
pub use runner::{MainWindow, WindowGem};
pub use winit;
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;
