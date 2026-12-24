//! Controls with names, so that scripts ask for "Jump" and not for a key.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use std::{fmt, fs, io};

use ae_core::log;
use ae_ecs::prelude::*;
use ae_platform::{GamepadButton, Input, KeyCode, MouseButton};
use ae_scene::Shown;
use ae_world::glam::Vec3;
use serde::{Deserialize, Serialize};

use crate::{Me, Saves};

/// From here on something that can be pressed a little counts as pressed.
const DOWN: f32 = 0.5;
/// Where the player's own controls are among the saved values.
const SAVED: &str = ".controls";
/// The newest form of the file.
const VERSION: u32 = 1;

/// Something that a player can press or push.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Press {
    /// A key, by its place on a US keyboard.
    Key(KeyCode),
    /// A button of the mouse.
    Mouse(MouseButton),
    /// A button of any gamepad, by its place.
    Pad(GamepadButton),
    /// A stick of any gamepad, in one direction.
    Stick(Stick),
}

/// A stick and the direction in which it is pushed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[allow(missing_docs, reason = "the names say it")]
pub enum Stick {
    LeftUp,
    LeftDown,
    LeftLeft,
    LeftRight,
    RightUp,
    RightDown,
    RightLeft,
    RightRight,
}

const KEYS: &[KeyCode] = {
    use KeyCode::*;
    &[
        KeyA,
        KeyB,
        KeyC,
        KeyD,
        KeyE,
        KeyF,
        KeyG,
        KeyH,
        KeyI,
        KeyJ,
        KeyK,
        KeyL,
        KeyM,
        KeyN,
        KeyO,
        KeyP,
        KeyQ,
        KeyR,
        KeyS,
        KeyT,
        KeyU,
        KeyV,
        KeyW,
        KeyX,
        KeyY,
        KeyZ,
        Digit0,
        Digit1,
        Digit2,
        Digit3,
        Digit4,
        Digit5,
        Digit6,
        Digit7,
        Digit8,
        Digit9,
        Space,
        Enter,
        Escape,
        Tab,
        Backspace,
        ShiftLeft,
        ShiftRight,
        ControlLeft,
        ControlRight,
        AltLeft,
        AltRight,
        ArrowUp,
        ArrowDown,
        ArrowLeft,
        ArrowRight,
        Insert,
        Delete,
        Home,
        End,
        PageUp,
        PageDown,
        CapsLock,
        Backquote,
        Minus,
        Equal,
        BracketLeft,
        BracketRight,
        Backslash,
        Semicolon,
        Quote,
        Comma,
        Period,
        Slash,
        IntlBackslash,
        F1,
        F2,
        F3,
        F4,
        F5,
        F6,
        F7,
        F8,
        F9,
        F10,
        F11,
        F12,
        Numpad0,
        Numpad1,
        Numpad2,
        Numpad3,
        Numpad4,
        Numpad5,
        Numpad6,
        Numpad7,
        Numpad8,
        Numpad9,
        NumpadAdd,
        NumpadSubtract,
        NumpadMultiply,
        NumpadDivide,
        NumpadDecimal,
        NumpadEnter,
    ]
};
const MOUSE: &[(MouseButton, &str, &str)] = &[
    (MouseButton::Left, "MouseLeft", "Left mouse button"),
    (MouseButton::Right, "MouseRight", "Right mouse button"),
    (MouseButton::Middle, "MouseMiddle", "Middle mouse button"),
    (MouseButton::Back, "MouseBack", "Mouse back"),
    (MouseButton::Forward, "MouseForward", "Mouse forward"),
];
const PAD: &[(GamepadButton, &str, &str)] = {
    use GamepadButton::*;
    &[
        (South, "PadSouth", "Gamepad A / Cross"),
        (East, "PadEast", "Gamepad B / Circle"),
        (West, "PadWest", "Gamepad X / Square"),
        (North, "PadNorth", "Gamepad Y / Triangle"),
        (LeftTrigger, "PadLeftShoulder", "Gamepad left shoulder"),
        (RightTrigger, "PadRightShoulder", "Gamepad right shoulder"),
        (LeftTrigger2, "PadLeftTrigger", "Gamepad left trigger"),
        (RightTrigger2, "PadRightTrigger", "Gamepad right trigger"),
        (LeftThumb, "PadLeftThumb", "Gamepad left stick pressed"),
        (RightThumb, "PadRightThumb", "Gamepad right stick pressed"),
        (Select, "PadSelect", "Gamepad view / share"),
        (Start, "PadStart", "Gamepad menu / options"),
        (DPadUp, "PadUp", "Gamepad cross up"),
        (DPadDown, "PadDown", "Gamepad cross down"),
        (DPadLeft, "PadLeft", "Gamepad cross left"),
        (DPadRight, "PadRight", "Gamepad cross right"),
    ]
};
const STICKS: &[(Stick, &str, &str)] = &[
    (Stick::LeftUp, "LeftStickUp", "Left stick up"),
    (Stick::LeftDown, "LeftStickDown", "Left stick down"),
    (Stick::LeftLeft, "LeftStickLeft", "Left stick left"),
    (Stick::LeftRight, "LeftStickRight", "Left stick right"),
    (Stick::RightUp, "RightStickUp", "Right stick up"),
    (Stick::RightDown, "RightStickDown", "Right stick down"),
    (Stick::RightLeft, "RightStickLeft", "Right stick left"),
    (Stick::RightRight, "RightStickRight", "Right stick right"),
];

impl Press {
    /// Everything that there is.
    pub fn all() -> impl Iterator<Item = Self> {
        let keys = KEYS.iter().map(|k| Self::Key(*k));
        let mouse = MOUSE.iter().map(|(b, ..)| Self::Mouse(*b));
        let pad = PAD.iter().map(|(b, ..)| Self::Pad(*b));
        let sticks = STICKS.iter().map(|(s, ..)| Self::Stick(*s));
        keys.chain(mouse).chain(pad).chain(sticks)
    }

    /// Whether it is on a gamepad.
    pub fn is_pad(self) -> bool {
        matches!(self, Self::Pad(_) | Self::Stick(_))
    }

    /// How files call it.
    fn key(self) -> String {
        match self {
            Self::Key(key) => format!("{key:?}"),
            Self::Mouse(b) => named(MOUSE, b).map_or_else(String::new, |n| n.0.into()),
            Self::Pad(b) => named(PAD, b).map_or_else(String::new, |n| n.0.into()),
            Self::Stick(s) => named(STICKS, s).map_or_else(String::new, |n| n.0.into()),
        }
    }

    fn from_key(key: &str) -> Option<Self> {
        Self::all().find(|p| p.key() == key)
    }

    /// How far it is pressed, from 0 to 1.
    fn strength(self, input: &Input) -> f32 {
        let on = |is_on: bool| f32::from(u8::from(is_on));
        match self {
            Self::Key(key) => on(input.key(key)),
            // A click on a button of the interface is not meant for the game.
            Self::Mouse(button) => on(input.button(button) && !input.is_covered()),
            Self::Pad(button) => (input.gamepads())
                .map(|pad| match pad.pressure(button) {
                    0.0 => on(pad.button(button)),
                    pressure => pressure,
                })
                .fold(0.0, f32::max),
            Self::Stick(stick) => (input.gamepads())
                .map(|pad| {
                    let ([x, y], [u, v]) = (pad.left_stick(), pad.right_stick());
                    match stick {
                        Stick::LeftUp => y,
                        Stick::LeftDown => -y,
                        Stick::LeftLeft => -x,
                        Stick::LeftRight => x,
                        Stick::RightUp => v,
                        Stick::RightDown => -v,
                        Stick::RightLeft => -u,
                        Stick::RightRight => u,
                    }
                })
                .fold(0.0, f32::max),
        }
    }

    /// Whether it was pressed in this frame, also if it was let go again at once. Sticks have
    /// no such moment.
    fn is_new(self, input: &Input) -> bool {
        match self {
            Self::Key(key) => input.key_just_pressed(key),
            Self::Mouse(button) => input.button_just_pressed(button) && !input.is_covered(),
            Self::Pad(button) => input.gamepads().any(|p| p.button_just_pressed(button)),
            Self::Stick(_) => false,
        }
    }
}

fn named<T: PartialEq>(
    all: &'static [(T, &'static str, &'static str)],
    one: T,
) -> Option<(&'static str, &'static str)> {
    let found = all.iter().find(|(other, ..)| *other == one)?;
    Some((found.1, found.2))
}

/// As people call it.
impl fmt::Display for Press {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match *self {
            Self::Mouse(b) => named(MOUSE, b),
            Self::Pad(b) => named(PAD, b),
            Self::Stick(s) => named(STICKS, s),
            Self::Key(key) => {
                let name = format!("{key:?}");
                let short = name.strip_prefix("Key").or(name.strip_prefix("Digit"));
                if let Some(short) = short {
                    return f.write_str(short);
                }
                // `ShiftLeft` is "Shift left".
                for (i, c) in name.chars().enumerate() {
                    if i > 0 && c.is_uppercase() {
                        write!(f, " {}", c.to_lowercase())?;
                    } else {
                        write!(f, "{c}")?;
                    }
                }
                return Ok(());
            }
        };
        f.write_str(name.map_or("?", |n| n.1))
    }
}

impl Serialize for Press {
    fn serialize<S: serde::Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.key())
    }
}

/// Things to press as files have them. What this version does not know is left out.
fn known<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<Press>, D::Error> {
    let keys = Vec::<String>::deserialize(from)?;
    Ok(keys.iter().filter_map(|k| Press::from_key(k)).collect())
}

/// Something that the player can do, and what it is done with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Control {
    /// What scripts call it, such as `Jump`.
    pub name: String,
    /// Any of these does it.
    #[serde(default, deserialize_with = "known")]
    pub by: Vec<Press>,
}

#[derive(Serialize, Deserialize)]
struct ControlFile {
    version: u32,
    controls: Vec<Control>,
}

#[derive(Serialize, Deserialize)]
struct Own(#[serde(deserialize_with = "known")] Vec<Press>);

/// The controls of the game, and those that the player has chosen instead.
///
/// They are in `controls.json` in the folder of the project. Without that file there are
/// `Ahead`, `Back`, `Left`, `Right`, `Jump`, `Run`, `Fire`, `Use` and `Menu`.
#[derive(Resource, Debug, Default)]
pub struct Controls {
    /// As the project has them.
    given: Vec<Control>,
    /// What counts, in the same order.
    now: Vec<Control>,
    /// How far each was pressed in the frame before.
    before: Vec<f32>,
    folder: Option<PathBuf>,
    /// The control for which the player is to press something.
    asks: Option<String>,
    /// The press that answered is not for the game.
    is_quiet: bool,
    /// The player has used a gamepad last.
    uses_pad: bool,
    /// Names that were asked for and do not exist, to say it once.
    missed: Mutex<BTreeSet<String>>,
}

impl Controls {
    /// The name of the file.
    pub const FILE: &'static str = "controls.json";

    /// Those of a project that has none of its own.
    pub fn usual() -> Vec<Control> {
        use KeyCode as K;
        let (key, pad) = (Press::Key, Press::Pad);
        let all: [(&str, &[Press]); 9] = [
            (
                "Ahead",
                &[key(K::KeyW), key(K::ArrowUp), Press::Stick(Stick::LeftUp)],
            ),
            (
                "Back",
                &[
                    key(K::KeyS),
                    key(K::ArrowDown),
                    Press::Stick(Stick::LeftDown),
                ],
            ),
            (
                "Left",
                &[
                    key(K::KeyA),
                    key(K::ArrowLeft),
                    Press::Stick(Stick::LeftLeft),
                ],
            ),
            (
                "Right",
                &[
                    key(K::KeyD),
                    key(K::ArrowRight),
                    Press::Stick(Stick::LeftRight),
                ],
            ),
            ("Jump", &[key(K::Space), pad(GamepadButton::South)]),
            ("Run", &[key(K::ShiftLeft), pad(GamepadButton::LeftThumb)]),
            (
                "Fire",
                &[
                    Press::Mouse(MouseButton::Left),
                    pad(GamepadButton::RightTrigger2),
                ],
            ),
            ("Use", &[key(K::KeyE), pad(GamepadButton::West)]),
            ("Menu", &[key(K::Escape), pad(GamepadButton::Start)]),
        ];
        let control = |(name, by): (&str, &[Press])| Control {
            name: name.into(),
            by: by.to_vec(),
        };
        all.map(control).into()
    }

    /// Reads those of a project.
    ///
    /// # Errors
    ///
    /// If there is a file that cannot be used.
    pub fn read(folder: &Path) -> io::Result<Vec<Control>> {
        let text = match fs::read_to_string(folder.join(Self::FILE)) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::usual()),
            Err(e) => return Err(e),
        };
        let file: ControlFile = serde_json::from_str(&text)?;
        if file.version > VERSION {
            return Err(io::Error::other("it is from a newer version of the engine"));
        }
        Ok(file.controls)
    }

    /// Writes those of a project. A crash in the middle leaves the old file as it was.
    ///
    /// # Errors
    ///
    /// If the file cannot be written.
    pub fn write(folder: &Path, controls: &[Control]) -> io::Result<()> {
        let file = ControlFile {
            version: VERSION,
            controls: controls.to_vec(),
        };
        let mut text = serde_json::to_string_pretty(&file)?;
        text.push('\n');
        let new = folder.join("controls.json-new");
        fs::write(&new, text)?;
        fs::rename(new, folder.join(Self::FILE))
    }

    /// Reads the file again before the next frame.
    pub fn forget(&mut self) {
        self.folder = None;
    }

    /// All controls as they are now, in their order.
    pub fn all(&self) -> &[Control] {
        &self.now
    }

    fn at(&self, name: &str) -> Option<usize> {
        let found = self.now.iter().position(|c| c.name == name);
        // Before the first frame there are none yet.
        if found.is_none() && self.folder.is_some() {
            let mut missed = self.missed.lock().unwrap_or_else(PoisonError::into_inner);
            if missed.insert(name.into()) {
                log::warn!(name, "there is no such control");
            }
        }
        found
    }

    /// How far it is pressed, from 0 to 1.
    fn strength(&self, name: &str, input: &Input) -> f32 {
        self.at(name).map_or(0.0, |i| self.strength_at(i, input))
    }

    fn strength_at(&self, i: usize, input: &Input) -> f32 {
        if self.is_quiet || self.asks.is_some() {
            return 0.0;
        }
        let all = self.now[i].by.iter().map(|p| p.strength(input));
        all.fold(0.0, f32::max).min(1.0)
    }

    fn was_down(&self, i: usize) -> bool {
        self.before.get(i).is_some_and(|b| *b >= DOWN)
    }

    fn is_pressed(&self, name: &str, input: &Input) -> bool {
        let Some(i) = self.at(name) else { return false };
        if self.is_quiet || self.asks.is_some() {
            return false;
        }
        let is_new = self.now[i].by.iter().any(|p| p.is_new(input));
        is_new || (!self.was_down(i) && self.strength_at(i, input) >= DOWN)
    }

    fn is_released(&self, name: &str, input: &Input) -> bool {
        let Some(i) = self.at(name) else { return false };
        self.was_down(i) && self.strength_at(i, input) < DOWN
    }

    /// Lets the player do something with something else, in place of what it was on the same
    /// device. If another control had it, that one gets the old one, so nothing is lost.
    fn choose(&mut self, name: &str, press: Press) {
        let Some(i) = self.at(name) else { return };
        let is_same = |p: &Press| p.is_pad() == press.is_pad();
        let old = self.now[i].by.iter().copied().find(is_same);
        for (other, control) in self.now.iter_mut().enumerate() {
            if other != i && control.by.contains(&press) {
                control.by.retain(|p| *p != press);
                control.by.extend(old);
            }
        }
        let by = &mut self.now[i].by;
        let place = by.iter().position(is_same).unwrap_or(by.len());
        by.retain(|p| !is_same(p));
        by.insert(place.min(by.len()), press);
    }

    /// Those that are not as the project has them.
    fn own(&self) -> BTreeMap<&str, Own> {
        let changed = self.now.iter().zip(&self.given).filter(|(a, b)| a != b);
        changed
            .map(|(c, _)| (c.name.as_str(), Own(c.by.clone())))
            .collect()
    }
}

/// Reads the file, and hears what the player presses for a control. Before all scripts.
pub(crate) fn begin(
    mut controls: ResMut<Controls>,
    mut saves: ResMut<Saves>,
    shown: Option<Res<Shown>>,
    input: Res<Input>,
) {
    let folder = shown.as_ref().map_or(Path::new(""), |s| s.folder());
    if controls.folder.as_deref() != Some(folder) {
        let given = Controls::read(folder).unwrap_or_else(|error| {
            log::error!("{} cannot be used: {error}", Controls::FILE);
            Controls::usual()
        });
        let own = saves.of::<BTreeMap<String, Own>>(SAVED).unwrap_or_default();
        let mut now = given.clone();
        for control in &mut now {
            if let Some(Own(by)) = own.get(&control.name) {
                control.by.clone_from(by);
            }
        }
        controls.before = vec![0.0; now.len()];
        (controls.given, controls.now) = (given, now);
        controls.folder = Some(folder.into());
    }
    let Some(name) = controls.asks.clone() else {
        return;
    };
    let is_new = |p: &Press| match p {
        // One that is pushed already while the menu is used does not count.
        Press::Stick(_) => p.strength(&input) >= 0.9,
        _ => p.is_new(&input),
    };
    let Some(press) = Press::all().find(is_new) else {
        return;
    };
    controls.asks = None;
    controls.is_quiet = true;
    // The way out, for whoever has changed their mind.
    if press != Press::Key(KeyCode::Escape) {
        controls.choose(&name, press);
        saves.put(SAVED, &controls.own());
    }
}

/// Remembers this frame for the next one. After all scripts.
pub(crate) fn end(mut controls: ResMut<Controls>, input: Res<Input>) {
    let controls = controls.bypass_change_detection();
    if controls.is_quiet {
        // Until it is let go, or it would do what it was just chosen for.
        let mut all = Press::all();
        controls.is_quiet = all.any(|p| p.strength(&input) >= DOWN);
        controls.before.fill(0.0);
        return;
    }
    let now = (0..controls.now.len()).map(|i| controls.strength_at(i, &input));
    controls.before = now.collect();
    let new = |is_pad| {
        let mut all = Press::all().filter(move |p| p.is_pad() == is_pad);
        all.any(|p| p.strength(&input) >= DOWN)
    };
    if input.gamepads().next().is_none() || new(false) {
        controls.uses_pad = false;
    } else if new(true) {
        controls.uses_pad = true;
    }
}

impl Me<'_> {
    fn controls(&self) -> (&Controls, &Input) {
        let world = self.world_ref();
        (world.resource(), world.resource())
    }

    /// Whether the player has just pressed a control, such as `"Jump"`. Ask in
    /// [`update`](crate::Script::update), as there can be frames without a tick.
    ///
    /// The panel Controls of the editor has them all.
    pub fn pressed(&self, control: &str) -> bool {
        let (controls, input) = self.controls();
        controls.is_pressed(control, input)
    }

    /// Whether the player holds a control.
    pub fn held(&self, control: &str) -> bool {
        self.strength(control) >= DOWN
    }

    /// Whether the player has just let go of a control.
    pub fn released(&self, control: &str) -> bool {
        let (controls, input) = self.controls();
        controls.is_released(control, input)
    }

    /// How far a control is pressed, from 0 to 1. Keys are 0 or 1, and sticks and triggers are
    /// also something between.
    pub fn strength(&self, control: &str) -> f32 {
        let (controls, input) = self.controls();
        controls.strength(control, input)
    }

    /// Where the player wants to go, by the controls `Ahead`, `Back`, `Left` and `Right`. x is
    /// to the right and -z ahead, and it is never longer than 1.
    pub fn steer(&self) -> Vec3 {
        let [left, right, ahead, back] =
            ["Left", "Right", "Ahead", "Back"].map(|name| self.strength(name));
        Vec3::new(right - left, 0.0, back - ahead).clamp_length_max(1.0)
    }

    /// The names of all controls, for a menu in which the player can change them.
    pub fn control_names(&self) -> Vec<String> {
        let all = self.controls().0.all().iter();
        all.map(|c| c.name.clone()).collect()
    }

    /// What a control is done with, as people call it, such as `Space`. For the device that the
    /// player used last, so a hint in the game is always right.
    pub fn control_text(&self, control: &str) -> String {
        let controls = self.controls().0;
        let Some(i) = controls.at(control) else {
            return String::new();
        };
        let by = &controls.now[i].by;
        let fits = by.iter().find(|p| p.is_pad() == controls.uses_pad);
        fits.or(by.first()).map_or("-".into(), Press::to_string)
    }

    /// Waits for the player to press something, which does this control from then on. It is kept
    /// for the next time that the game runs. Escape leaves it as it was.
    pub fn ask_for_control(&mut self, control: &str) {
        let mut controls = self.world().resource_mut::<Controls>();
        if controls.at(control).is_some() {
            controls.asks = Some(control.into());
        }
    }

    /// The control for which the player is to press something now.
    pub fn asked_control(&self) -> Option<&str> {
        self.controls().0.asks.as_deref()
    }

    /// Gives all controls back what the game came with.
    pub fn reset_controls(&mut self) {
        let mut controls = self.world().resource_mut::<Controls>();
        controls.now = controls.given.clone();
        self.forget(SAVED);
    }
}
