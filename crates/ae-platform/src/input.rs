//! What the input devices are doing.

use std::collections::HashSet;

use ae_ecs::prelude::*;
use winit::event::MouseButton;
use winit::keyboard::KeyCode;

use crate::Gamepad;

/// The keyboard, mouse and gamepads in this frame.
///
/// "Just" means since the previous frame, so read those in
/// [`Update`](ae_app::Update): a tick can miss a frame or run several times in one.
#[derive(Resource, Debug, Default)]
pub struct Input {
    keys: HashSet<KeyCode>,
    keys_pressed: HashSet<KeyCode>,
    keys_released: HashSet<KeyCode>,
    buttons: HashSet<MouseButton>,
    buttons_pressed: HashSet<MouseButton>,
    buttons_released: HashSet<MouseButton>,
    view: [u32; 2],
    covered: bool,
    pointer: Option<[f32; 2]>,
    motion: [f32; 2],
    scroll: [f32; 2],
    /// By place. A place is empty after its gamepad was disconnected.
    pub(crate) gamepads: Vec<Option<Gamepad>>,
}

impl Input {
    /// Whether a key is held. Keys are named by their place on a US keyboard, so controls
    /// such as WASD stay in place on every layout.
    pub fn key(&self, key: KeyCode) -> bool {
        self.keys.contains(&key)
    }

    /// Whether a key was just pressed. Holding it does not repeat.
    pub fn key_just_pressed(&self, key: KeyCode) -> bool {
        self.keys_pressed.contains(&key)
    }

    /// Whether a key was just let go.
    pub fn key_just_released(&self, key: KeyCode) -> bool {
        self.keys_released.contains(&key)
    }

    /// Whether a mouse button is held.
    pub fn button(&self, button: MouseButton) -> bool {
        self.buttons.contains(&button)
    }

    /// Whether a mouse button was just pressed.
    pub fn button_just_pressed(&self, button: MouseButton) -> bool {
        self.buttons_pressed.contains(&button)
    }

    /// Whether a mouse button was just let go.
    pub fn button_just_released(&self, button: MouseButton) -> bool {
        self.buttons_released.contains(&button)
    }

    /// Whether the pointer is over a button or a panel of the game, so that a click is not meant
    /// for what is behind it.
    pub fn is_covered(&self) -> bool {
        self.covered
    }

    /// Says whether something of the interface is under the pointer.
    pub fn set_covered(&mut self, covered: bool) {
        self.covered = covered;
    }

    /// Width and height of what the player sees, in the same pixels as the
    /// [`pointer`](Self::pointer). Both are 0 as long as there is no picture.
    pub fn view_size(&self) -> [u32; 2] {
        self.view
    }

    /// Where the pointer is, in physical pixels from the top left, if it is in the window.
    pub fn pointer(&self) -> Option<[f32; 2]> {
        self.pointer
    }

    /// How far the mouse has just moved. Not limited by the edge of the screen.
    pub fn motion(&self) -> [f32; 2] {
        self.motion
    }

    /// How far the wheel or touchpad has just scrolled, in lines.
    pub fn scroll(&self) -> [f32; 2] {
        self.scroll
    }

    /// The gamepad at a place, counted from 0. It keeps its place while it is connected.
    pub fn gamepad(&self, place: usize) -> Option<&Gamepad> {
        self.gamepads.get(place)?.as_ref()
    }

    /// All connected gamepads.
    pub fn gamepads(&self) -> impl Iterator<Item = &Gamepad> {
        self.gamepads.iter().flatten()
    }

    /// Presses or releases a key. The window does this by itself; this is for programs that
    /// show a game inside of something else, and for tests.
    pub fn set_key(&mut self, key: KeyCode, pressed: bool) {
        let (just, gone) = (&mut self.keys_pressed, &mut self.keys_released);
        set(&mut self.keys, just, key, pressed, |key| {
            gone.insert(key);
        });
    }

    /// Presses or releases a mouse button, like [`set_key`](Self::set_key).
    pub fn set_button(&mut self, button: MouseButton, pressed: bool) {
        let (just, gone) = (&mut self.buttons_pressed, &mut self.buttons_released);
        set(&mut self.buttons, just, button, pressed, |button| {
            gone.insert(button);
        });
    }

    /// Says how large the picture is, like [`set_key`](Self::set_key).
    pub fn set_view_size(&mut self, size: [u32; 2]) {
        self.view = size;
    }

    /// Says where the pointer is, like [`set_key`](Self::set_key).
    pub fn set_pointer(&mut self, pointer: Option<[f32; 2]>) {
        self.pointer = pointer;
    }

    /// Moves the mouse, like [`set_key`](Self::set_key).
    pub fn add_motion(&mut self, [x, y]: [f32; 2]) {
        self.motion[0] += x;
        self.motion[1] += y;
    }

    /// Turns the wheel, like [`set_key`](Self::set_key).
    pub fn add_scroll(&mut self, [x, y]: [f32; 2]) {
        self.scroll[0] += x;
        self.scroll[1] += y;
    }

    /// Lets go of everything. A window without focus is not told about released keys.
    pub fn release_all(&mut self) {
        self.keys_released.extend(self.keys.drain());
        self.buttons_released.extend(self.buttons.drain());
        for pad in self.gamepads.iter_mut().flatten() {
            *pad = Gamepad::default();
        }
    }

    /// Forgets what has "just" happened. Whoever feeds the input calls it after each frame.
    pub fn end_frame(&mut self) {
        self.keys_pressed.clear();
        self.keys_released.clear();
        self.buttons_released.clear();
        self.buttons_pressed.clear();
        self.motion = [0.0; 2];
        self.scroll = [0.0; 2];
        for pad in self.gamepads.iter_mut().flatten() {
            pad.end_frame();
        }
    }
}

pub(crate) fn set<T: Copy + Eq + std::hash::Hash>(
    held: &mut HashSet<T>,
    just: &mut HashSet<T>,
    what: T,
    pressed: bool,
    release: impl FnOnce(T),
) {
    if !pressed {
        if held.remove(&what) {
            release(what);
        }
    } else if held.insert(what) {
        just.insert(what);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn holding_a_key_is_one_press() {
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        assert!(input.key(KeyCode::KeyW) && input.key_just_pressed(KeyCode::KeyW));
        input.end_frame();
        // The system repeats a held key.
        input.set_key(KeyCode::KeyW, true);
        assert!(input.key(KeyCode::KeyW) && !input.key_just_pressed(KeyCode::KeyW));
    }

    #[test]
    fn a_click_within_one_frame_is_not_lost() {
        let mut input = Input::default();
        input.set_button(MouseButton::Left, true);
        input.set_button(MouseButton::Left, false);
        assert!(!input.button(MouseButton::Left));
        assert!(input.button_just_pressed(MouseButton::Left));
    }

    #[test]
    fn losing_focus_releases_keys() {
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        input.release_all();
        assert!(!input.key(KeyCode::KeyW));
    }
}
