//! Windows and input.
//!
//! # Owns
//!
//! The main window, the state of keyboard, mouse and gamepads, and the loop that turns the system's
//! events into frames.
//!
//! # Does not own
//!
//! Drawing. A renderer takes the window from [`MainWindow`].
//!
//! `winit` provides the windows. [`KeyCode`] and [`MouseButton`] are its types. `gilrs` provides
//! the gamepads and [`GamepadButton`].

mod gamepad;
mod input;
mod pace;
mod runner;

pub use gamepad::Gamepad;
pub use gilrs::Button as GamepadButton;
pub use input::{Input, Stride, Typed};
pub use pace::Pace;
pub use runner::{MainWindow, WindowGem};
pub use winit;
pub use winit::event::MouseButton;
pub use winit::keyboard::KeyCode;
