//! What the gamepads are doing.

use std::collections::{HashMap, HashSet};

use ae_core::log;
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};

use crate::Input;
use crate::input::set;

/// A gamepad that is connected. Buttons are named by their place, so
/// [`South`](Button::South) is A on an Xbox gamepad and the cross on a PlayStation one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gamepad {
    buttons: HashSet<Button>,
    buttons_pressed: HashSet<Button>,
    /// How far buttons are pressed that can tell, such as triggers.
    pressure: HashMap<Button, f32>,
    axes: HashMap<Axis, f32>,
}

impl Gamepad {
    /// Whether a button is held.
    pub fn button(&self, button: Button) -> bool {
        self.buttons.contains(&button)
    }

    /// Whether a button was just pressed.
    pub fn button_just_pressed(&self, button: Button) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// How far a button is pressed, from 0 to 1. The triggers are
    /// [`LeftTrigger2`](Button::LeftTrigger2) and [`RightTrigger2`](Button::RightTrigger2).
    pub fn pressure(&self, button: Button) -> f32 {
        self.pressure.get(&button).copied().unwrap_or(0.0)
    }

    /// The left stick: right and up are 1, left and down are -1. It is 0 near the middle.
    pub fn left_stick(&self) -> [f32; 2] {
        [Axis::LeftStickX, Axis::LeftStickY].map(|axis| self.axis(axis))
    }

    /// The right stick, like the left one.
    pub fn right_stick(&self) -> [f32; 2] {
        [Axis::RightStickX, Axis::RightStickY].map(|axis| self.axis(axis))
    }

    fn axis(&self, axis: Axis) -> f32 {
        self.axes.get(&axis).copied().unwrap_or(0.0)
    }

    pub(crate) fn end_frame(&mut self) {
        self.buttons_pressed.clear();
    }

    fn apply(&mut self, event: EventType) {
        match event {
            EventType::ButtonPressed(button, _) => {
                set(
                    &mut self.buttons,
                    &mut self.buttons_pressed,
                    button,
                    true,
                    drop,
                );
            }
            EventType::ButtonReleased(button, _) => {
                set(
                    &mut self.buttons,
                    &mut self.buttons_pressed,
                    button,
                    false,
                    drop,
                );
            }
            EventType::ButtonChanged(button, value, _) => {
                self.pressure.insert(button, value);
            }
            EventType::AxisChanged(axis, value, _) => {
                self.axes.insert(axis, value);
            }
            _ => {}
        }
    }
}

/// The connection to the system's gamepads.
pub(crate) struct Gamepads {
    /// None if the system has no support for them.
    system: Option<Gilrs>,
    places: HashMap<GamepadId, usize>,
}

impl Gamepads {
    pub(crate) fn new() -> Self {
        let system = Gilrs::new()
            .inspect_err(|error| log::warn!(%error, "gamepads do not work"))
            .ok();
        Self {
            system,
            places: HashMap::new(),
        }
    }

    /// Takes in what has happened since the last call. Without focus, only connecting and
    /// disconnecting counts, since gamepads do not follow the focus by themselves.
    pub(crate) fn update(&mut self, input: &mut Input, has_focus: bool) {
        let Some(system) = &mut self.system else {
            return;
        };
        while let Some(event) = system.next_event() {
            let pads = &mut input.gamepads;
            if event.event == EventType::Disconnected {
                if let Some(place) = self.places.remove(&event.id) {
                    pads[place] = None;
                    log::info!(place, "gamepad disconnected");
                }
                continue;
            }
            let place = *self.places.entry(event.id).or_insert_with(|| {
                let place = connect(pads);
                log::info!(
                    place,
                    name = system.gamepad(event.id).name(),
                    "gamepad connected"
                );
                place
            });
            if let (true, Some(pad)) = (has_focus, &mut pads[place]) {
                pad.apply(event.event);
            }
        }
    }
}

/// Gives a new gamepad the first free place, so that a player whose gamepad comes back
/// gets their old one.
fn connect(pads: &mut Vec<Option<Gamepad>>) -> usize {
    let place = pads.iter().position(Option::is_none).unwrap_or(pads.len());
    if place == pads.len() {
        pads.push(None);
    }
    pads[place] = Some(Gamepad::default());
    place
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gamepad_that_comes_back_gets_its_old_place() {
        let mut input = Input::default();
        for place in 0..3 {
            assert_eq!(connect(&mut input.gamepads), place);
        }
        input.gamepads[1] = None;
        assert_eq!(input.gamepad(1), None);
        assert!(input.gamepad(2).is_some());
        assert_eq!(input.gamepads().count(), 2);
        assert_eq!(connect(&mut input.gamepads), 1);
        assert_eq!(input.gamepad(9), None);
    }

    #[test]
    fn losing_focus_lets_go_of_sticks_and_buttons() {
        let mut input = Input::default();
        connect(&mut input.gamepads);
        let pad = input.gamepads[0].as_mut().unwrap();
        pad.axes.insert(Axis::LeftStickY, 1.0);
        pad.buttons.insert(Button::South);
        assert_eq!(pad.left_stick(), [0.0, 1.0]);
        input.release_all();
        assert_eq!(input.gamepad(0), Some(&Gamepad::default()));
    }
}
