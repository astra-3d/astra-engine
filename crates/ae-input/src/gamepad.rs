//! What a gamepad is doing.

use std::collections::{HashMap, HashSet};

use crate::GamepadButton;
use crate::input::set;

/// A gamepad that is connected. Buttons are named by their place, so
/// [`South`](GamepadButton::South) is A on an Xbox gamepad and the cross on a PlayStation one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gamepad {
    buttons: HashSet<GamepadButton>,
    buttons_pressed: HashSet<GamepadButton>,
    /// How far buttons are pressed that can tell, such as triggers.
    pressure: HashMap<GamepadButton, f32>,
    left: [f32; 2],
    right: [f32; 2],
}

impl Gamepad {
    /// Whether a button is held.
    pub fn button(&self, button: GamepadButton) -> bool {
        self.buttons.contains(&button)
    }

    /// Whether a button was just pressed.
    pub fn button_just_pressed(&self, button: GamepadButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// How far a button is pressed, from 0 to 1. The triggers are
    /// [`LeftTrigger2`](GamepadButton::LeftTrigger2) and
    /// [`RightTrigger2`](GamepadButton::RightTrigger2).
    pub fn pressure(&self, button: GamepadButton) -> f32 {
        self.pressure.get(&button).copied().unwrap_or(0.0)
    }

    /// The left stick: right and up are 1, left and down are -1. It is 0 near the middle.
    pub fn left_stick(&self) -> [f32; 2] {
        self.left
    }

    /// The right stick, like the left one.
    pub fn right_stick(&self) -> [f32; 2] {
        self.right
    }

    /// Presses or releases a button. The window does this by itself; this is for programs that
    /// have gamepads from elsewhere, and for tests.
    pub fn set_button(&mut self, button: GamepadButton, pressed: bool) {
        let (held, just) = (&mut self.buttons, &mut self.buttons_pressed);
        set(held, just, button, pressed, drop);
    }

    /// Says how far a button is pressed, like [`set_button`](Self::set_button).
    pub fn set_pressure(&mut self, button: GamepadButton, pressure: f32) {
        self.pressure.insert(button, pressure);
    }

    /// Moves the left stick, like [`set_button`](Self::set_button).
    pub fn set_left_stick(&mut self, stick: [f32; 2]) {
        self.left = stick;
    }

    /// Moves the right stick, like [`set_button`](Self::set_button).
    pub fn set_right_stick(&mut self, stick: [f32; 2]) {
        self.right = stick;
    }

    pub(crate) fn end_frame(&mut self) {
        self.buttons_pressed.clear();
    }
}
