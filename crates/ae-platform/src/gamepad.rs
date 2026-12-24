//! From the gamepads of the system to [`Input`].

use std::collections::HashMap;

use ae_core::log;
use ae_input::{Gamepad, GamepadButton, Input};
use gilrs::{Axis, Button, EventType, GamepadId, Gilrs};

/// None for buttons without a name.
fn button(button: Button) -> Option<GamepadButton> {
    macro_rules! same {
        ($($name:ident)*) => {
            match button {
                $(Button::$name => Some(GamepadButton::$name),)*
                Button::Unknown => None,
            }
        };
    }
    same!(
        South East North West C Z LeftTrigger LeftTrigger2 RightTrigger RightTrigger2
        Select Start Mode LeftThumb RightThumb DPadUp DPadDown DPadLeft DPadRight
    )
}

fn apply(pad: &mut Gamepad, event: EventType) {
    match event {
        EventType::ButtonPressed(which, _) => {
            if let Some(which) = button(which) {
                pad.set_button(which, true);
            }
        }
        EventType::ButtonReleased(which, _) => {
            if let Some(which) = button(which) {
                pad.set_button(which, false);
            }
        }
        EventType::ButtonChanged(which, value, _) => {
            if let Some(which) = button(which) {
                pad.set_pressure(which, value);
            }
        }
        EventType::AxisChanged(axis, value, _) => {
            let ([x, y], [u, v]) = (pad.left_stick(), pad.right_stick());
            match axis {
                Axis::LeftStickX => pad.set_left_stick([value, y]),
                Axis::LeftStickY => pad.set_left_stick([x, value]),
                Axis::RightStickX => pad.set_right_stick([value, v]),
                Axis::RightStickY => pad.set_right_stick([u, value]),
                _ => {}
            }
        }
        _ => {}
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
            if event.event == EventType::Disconnected {
                if let Some(place) = self.places.remove(&event.id) {
                    input.disconnect_gamepad(place);
                    log::info!(place, "gamepad disconnected");
                }
                continue;
            }
            let place = *self.places.entry(event.id).or_insert_with(|| {
                let place = input.connect_gamepad();
                log::info!(
                    place,
                    name = system.gamepad(event.id).name(),
                    "gamepad connected"
                );
                place
            });
            if let (true, Some(pad)) = (has_focus, input.gamepad_mut(place)) {
                apply(pad, event.event);
            }
        }
    }
}
