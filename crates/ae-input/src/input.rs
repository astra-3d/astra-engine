//! What the input devices are doing.

use std::collections::HashSet;

use ae_ecs::prelude::*;

use crate::{Gamepad, KeyCode, MouseButton};

/// How far a key moves or deletes in a text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stride {
    /// One letter.
    #[default]
    Letter,
    /// A word.
    Word,
    /// To the end of the line.
    Line,
}

/// Something that was typed, for fields with text. Unlike keys, it depends on the layout of the
/// keyboard, and it repeats while a key is held.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    /// Letters.
    Text(String),
    /// Letters that are not final yet, as when writing Japanese, and where the caret is in them.
    Composing(String, Option<usize>),
    /// A key without a letter, such as an arrow key.
    Key {
        /// Which one.
        key: KeyCode,
        /// Whether Shift is held, which selects.
        shift: bool,
        /// How far it goes with the other keys that are held.
        stride: Stride,
    },
    /// A letter with Control, or with Command on a Mac, such as `'c'` to copy. The other value is
    /// whether Shift is held.
    Shortcut(char, bool),
}

/// The keyboard, mouse and gamepads in this frame.
///
/// "Just" means since the previous frame, so read those in the schedule `Update`: a tick can
/// miss a frame or run several times in one.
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
    typed: Vec<Typed>,
    typing: Option<[f32; 4]>,
    /// Until the end of the frame in which the last text was typed, so that the Enter that sends
    /// it does nothing else.
    is_quiet: bool,
    wants_lock: bool,
    is_locked: bool,
    lacks_focus: bool,
    /// By place. A place is empty after its gamepad was disconnected.
    gamepads: Vec<Option<Gamepad>>,
}

impl Input {
    /// Whether a key is held. Keys are named by their place on a US keyboard, so controls
    /// such as WASD stay in place on every layout.
    ///
    /// No key is held or pressed while the player [types](Self::is_typing).
    pub fn key(&self, key: KeyCode) -> bool {
        !self.is_quiet && self.keys.contains(&key)
    }

    /// Whether a key was just pressed. Holding it does not repeat.
    pub fn key_just_pressed(&self, key: KeyCode) -> bool {
        !self.is_quiet && self.keys_pressed.contains(&key)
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

    /// What was typed in this frame, in this order.
    pub fn typed(&self) -> &[Typed] {
        &self.typed
    }

    /// Whether the player writes into a field of the interface. Then no keys are for the game.
    pub fn is_typing(&self) -> bool {
        self.typing.is_some()
    }

    /// Where the player writes: left, top, width and height in physical pixels. Windows for
    /// choosing letters, as for Japanese, open there.
    pub fn typing(&self) -> Option<[f32; 4]> {
        self.typing
    }

    /// Says that the player begins to write, or ends it with `None`.
    pub fn set_typing(&mut self, area: Option<[f32; 4]>) {
        self.typing = area;
        self.is_quiet |= area.is_some();
    }

    /// Types something, like [`set_key`](Self::set_key).
    pub fn add_typed(&mut self, typed: Typed) {
        self.typed.push(typed);
    }

    /// Width and height of what the player sees, in the same pixels as the
    /// [`pointer`](Self::pointer). Both are 0 as long as there is no picture.
    pub fn view_size(&self) -> [u32; 2] {
        self.view
    }

    /// Where the pointer is, in physical pixels from the top left, if it is in the window. While
    /// it is [locked](Self::is_pointer_locked), that is the middle of the picture.
    pub fn pointer(&self) -> Option<[f32; 2]> {
        if self.is_locked {
            return Some(self.view.map(|side| side as f32 / 2.0));
        }
        self.pointer
    }

    /// Hides the pointer and holds it, so that the mouse only looks around, or gives it back.
    /// The window does it as soon as it can: not while another program is in front.
    pub fn lock_pointer(&mut self, locked: bool) {
        self.wants_lock = locked;
    }

    /// Whether the game wants the pointer locked.
    pub fn wants_pointer_lock(&self) -> bool {
        self.wants_lock
    }

    /// Whether the pointer is locked now.
    pub fn is_pointer_locked(&self) -> bool {
        self.is_locked
    }

    /// Says whether the pointer is locked, like [`set_key`](Self::set_key).
    pub fn set_pointer_locked(&mut self, locked: bool) {
        self.is_locked = locked;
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

    /// Whether the player looks at the game, and not at another window.
    pub fn has_focus(&self) -> bool {
        !self.lacks_focus
    }

    /// Says whether the player looks at the game, like [`set_key`](Self::set_key).
    pub fn set_focus(&mut self, has_focus: bool) {
        self.lacks_focus = !has_focus;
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

    /// Connects a gamepad and returns its place. That is the first free one, so that a player
    /// whose gamepad comes back gets their old place.
    pub fn connect_gamepad(&mut self) -> usize {
        let pads = &mut self.gamepads;
        let place = pads.iter().position(Option::is_none).unwrap_or(pads.len());
        if place == pads.len() {
            pads.push(None);
        }
        pads[place] = Some(Gamepad::default());
        place
    }

    /// Takes the gamepad at a place away. The others keep their places.
    pub fn disconnect_gamepad(&mut self, place: usize) {
        if let Some(pad) = self.gamepads.get_mut(place) {
            *pad = None;
        }
    }

    /// The gamepad at a place, to press its buttons.
    pub fn gamepad_mut(&mut self, place: usize) -> Option<&mut Gamepad> {
        self.gamepads.get_mut(place)?.as_mut()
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
        self.typed.clear();
        self.is_quiet = self.typing.is_some();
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
    fn keys_are_not_for_the_game_while_somebody_types() {
        let mut input = Input::default();
        input.set_typing(Some([0.0; 4]));
        input.set_key(KeyCode::KeyW, true);
        assert!(!input.key(KeyCode::KeyW) && !input.key_just_pressed(KeyCode::KeyW));
        input.end_frame();
        // The key that ends it is not for the game either.
        input.set_key(KeyCode::Enter, true);
        input.set_typing(None);
        assert!(!input.key_just_pressed(KeyCode::Enter));
        input.end_frame();
        assert!(!input.key_just_pressed(KeyCode::Enter) && input.key(KeyCode::KeyW));
    }

    #[test]
    fn a_locked_pointer_is_in_the_middle() {
        let mut input = Input::default();
        input.set_view_size([800, 600]);
        input.set_pointer(Some([3.0, 4.0]));
        input.lock_pointer(true);
        assert_eq!(
            input.pointer(),
            Some([3.0, 4.0]),
            "nobody has locked it yet"
        );
        input.set_pointer_locked(true);
        assert_eq!(input.pointer(), Some([400.0, 300.0]));
    }

    #[test]
    fn losing_focus_releases_keys() {
        let mut input = Input::default();
        input.set_key(KeyCode::KeyW, true);
        input.release_all();
        assert!(!input.key(KeyCode::KeyW));
    }

    #[test]
    fn a_gamepad_that_comes_back_gets_its_old_place() {
        let mut input = Input::default();
        for place in 0..3 {
            assert_eq!(input.connect_gamepad(), place);
        }
        input.disconnect_gamepad(1);
        assert_eq!(input.gamepad(1), None);
        assert!(input.gamepad(2).is_some());
        assert_eq!(input.gamepads().count(), 2);
        assert_eq!(input.connect_gamepad(), 1);
        assert_eq!(input.gamepad(9), None);
    }

    #[test]
    fn losing_focus_lets_go_of_sticks_and_buttons() {
        let mut input = Input::default();
        let place = input.connect_gamepad();
        let pad = input.gamepad_mut(place).unwrap();
        pad.set_left_stick([0.0, 1.0]);
        pad.set_button(crate::GamepadButton::South, true);
        input.release_all();
        assert_eq!(input.gamepad(0), Some(&Gamepad::default()));
    }
}
