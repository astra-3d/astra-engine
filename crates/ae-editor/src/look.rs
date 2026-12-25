//! Colours, sizes, fonts and icons of the window.
//!
//! They are those of Astra VFX, so that all Astra programs look alike. Whoever changes a colour
//! here changes it in `crates/astra-vfx/src/look.rs` of that repository too.

use astra::style::{Anchors, Theme};
use astra::text::FontSystem;
use astra::ui::PaintCx;
use astra::widgets::TextCache;
use astra::{Color, FontFamily, FontWeight, Point, Size, TextStyle};
use std::cell::RefCell;
use std::collections::HashMap;

/// A colour of the form 0xRRGGBB.
pub const fn hex(color: u32) -> Color {
    Color::from_hex(color)
}

/// Behind the 3D view, and tabs that are open.
pub const CANVAS: Color = hex(0x1B2124);
/// Bars and panels.
pub const BAR: Color = hex(0x14191C);
/// Fields, headings of sections and what lies over the 3D view.
pub const CARD: Color = hex(0x0F1316);
/// Text that matters.
pub const TITLE: Color = hex(0xB8BABA);
/// Other text, and what is turned off.
pub const LABEL: Color = hex(0x6A6E70);
/// Lines, and text that matters least.
pub const WIRE: Color = hex(0x454A4C);
/// What is selected or on.
pub const SELECTED: Color = hex(0x138FA3);
/// The edge around what is selected in the scene.
pub const EDGE: Color = hex(0x2CC4DC);
/// Something that went wrong.
pub const WRONG: Color = hex(0xFF7A5C);
/// Something that may go wrong.
pub const CARE: Color = hex(0xFFB43D);
/// The three axes.
pub const AXES: [Color; 3] = [hex(0xE8486A), hex(0x6FCB4B), hex(0x3F8CF0)];

/// Bundled, so that the window looks the same on every machine.
const INTER: &[u8] = include_bytes!("../assets/fonts/InterVariable.ttf");
/// The icons.
const PHOSPHOR: &[u8] = include_bytes!("../assets/fonts/Phosphor-Duotone.ttf");

/// The theme of the window. Outlines have the colour of the canvas, and fields are flat and
/// dark.
pub fn theme() -> Theme {
    let mut theme = Theme::dark().with_font_family(FontFamily::named("Inter Variable"));
    theme.anchors = Anchors {
        background: CARD,
        surface: BAR,
        text: TITLE,
        text_muted: LABEL,
        accent: SELECTED,
        border: CANVAS,
        canvas: CANVAS,
    };
    // Not zero: entries of menus have one less.
    theme.metrics.card_radius = 1.;
    theme
}
/// The fonts of the window.
pub fn fonts() -> FontSystem {
    let mut fonts = FontSystem::without_system_fonts();
    fonts.register_font(INTER.to_vec());
    fonts.register_font(PHOSPHOR.to_vec());
    fonts
}
/// The size of names of panels.
pub const PANEL: f32 = 12.;
/// The style of names of panels.
pub fn panel() -> TextStyle {
    text(1.).with_size(PANEL)
}
/// The style of the name of the program.
pub fn title() -> TextStyle {
    text(1.).with_size(14.)
}
/// The style of all other text, times a size.
pub fn text(size: f32) -> TextStyle {
    let body = theme().typography.body;
    body.with_size(13. * size)
        .with_weight(FontWeight::new(620.))
}
/// How wide a text is at size 1. Every text is measured once.
pub fn width(line: &str) -> f32 {
    thread_local! {
        static KNOWN: RefCell<(FontSystem, HashMap<String, Size>)> =
            RefCell::new((fonts(), HashMap::new()));
    }
    KNOWN.with(|known| {
        let (fonts, known) = &mut *known.borrow_mut();
        if let Some(size) = known.get(line) {
            return size.width;
        }
        let size = TextCache::default().get(fonts, line, &text(1.)).size();
        known.insert(line.into(), size);
        size.width
    })
}
/// How wide the name of a panel is. Texts grow evenly with their size.
pub fn panel_width(name: &str) -> f32 {
    width(name) * PANEL / 13.
}

/// An icon of Phosphor, in two tones: a faint body and lines.
///
/// The library comes as a font, so an icon is drawn as text is: sharp at every size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Icon {
    body: &'static str,
    lines: &'static str,
}
const fn duotone(body: &'static str, lines: &'static str) -> Icon {
    Icon { body, lines }
}
/// Only the lines, for buttons.
const fn outline(lines: &'static str) -> Icon {
    Icon { body: "", lines }
}
fn icon_style(size: f32) -> TextStyle {
    let mut style = TextStyle::default().with_size(size);
    style.family = FontFamily::named("Phosphor-Duotone");
    style
}

/// The laid-out icon, kept from frame to frame.
#[derive(Default)]
pub struct IconText([TextCache; 2]);
impl IconText {
    /// Draws an icon of this size around a point.
    pub fn paint(&mut self, cx: &mut PaintCx<'_>, icon: Icon, at: Point, size: f32, color: Color) {
        let style = icon_style(size);
        let tones = [(icon.body, color.fade(0.28)), (icon.lines, color)];
        for (cache, (glyph, color)) in self.0.iter_mut().zip(tones) {
            let text = cache.get(cx.fonts(), glyph, &style);
            let size = text.size();
            let corner = Point::new(at.x - size.width / 2., at.y - size.height / 2.);
            cx.list().text(corner, &text, color);
        }
    }
}

pub const LOGO: Icon = duotone("\u{e652}", "\u{e653}"); // planet
pub const OBJECT: Icon = duotone("\u{ec7c}", "\u{ec7d}"); // cube-transparent
pub const FOLDER: Icon = duotone("\u{e24a}", "\u{e24b}");
/// A film.
pub const SCENE: Icon = duotone("\u{e8c2}", "\u{e8c3}"); // film-slate
/// A cube.
pub const MODEL: Icon = duotone("\u{e1da}", "\u{e1db}"); // cube
pub const IMAGE: Icon = duotone("\u{e2ca}", "\u{e2cb}");
/// A file with code.
pub const CODE: Icon = duotone("\u{e914}", "\u{e915}"); // file-code
/// The gear of Rust, from the Material Icon Theme.
pub const RUST: Icon = outline("\u{f500}");
pub const RUST_COLOR: Color = hex(0xFF7043);
/// A camera.
pub const CAMERA: Icon = duotone("\u{e4da}", "\u{e4db}"); // video-camera
/// A sound.
pub const SOUND: Icon = duotone("\u{e44a}", "\u{e44b}"); // speaker-high
/// Sparkles.
pub const EFFECT: Icon = duotone("\u{e6a2}", "\u{e6a3}"); // sparkle
/// Painting in the scene.
pub const BRUSH: Icon = duotone("\u{e6f0}", "\u{e6f1}"); // paint-brush
/// Taking paint away.
pub const ERASER: Icon = duotone("\u{e21e}", "\u{e21f}");
/// Colours and materials.
pub const PALETTE: Icon = duotone("\u{e6c8}", "\u{e6c9}");
/// An arrow that flows.
pub const GRAPH: Icon = duotone("\u{e6ec}", "\u{e6ed}"); // flow-arrow
/// A sheet.
pub const FILE: Icon = duotone("\u{e230}", "\u{e231}");
/// A piece of a puzzle.
pub const PART: Icon = duotone("\u{e596}", "\u{e597}"); // puzzle-piece
pub const INFO: Icon = duotone("\u{e2ce}", "\u{e2cf}");
/// A triangle with a mark.
pub const WARNING: Icon = duotone("\u{e4e0}", "\u{e4e1}");
pub const ERROR: Icon = duotone("\u{e4e2}", "\u{e4e3}"); // warning-circle

/// Begins.
pub const PLAY: Icon = duotone("\u{e3d0}", "\u{e3d1}");
/// Two bars.
pub const PAUSE: Icon = duotone("\u{e39e}", "\u{e39f}");
/// A square.
pub const STOP: Icon = duotone("\u{e46c}", "\u{e46d}");
/// One step.
pub const STEP: Icon = duotone("\u{e5a6}", "\u{e5a7}"); // skip-forward
/// A plus.
pub const PLUS: Icon = outline("\u{e3d5}");
/// A bin.
pub const TRASH: Icon = outline("\u{e4a7}");
/// Something is seen.
pub const EYE: Icon = outline("\u{e221}");
pub const EYE_OFF: Icon = outline("\u{e225}");
/// An arrow down.
pub const DOWN: Icon = outline("\u{e137}");
/// An arrow up.
pub const UP: Icon = outline("\u{e13d}");
/// An arrow to the right.
pub const RIGHT: Icon = outline("\u{e13b}");
/// Three dots.
pub const MORE: Icon = outline("\u{e209}"); // dots-three-vertical
/// As in the beginning.
pub const RESET: Icon = outline("\u{e039}");
/// Shows everything.
pub const FIT: Icon = outline("\u{e1d1}");
pub const FULL: Icon = outline("\u{ed6f}");
pub const SMALL: Icon = outline("\u{e1cf}");
/// Four arrows from the middle.
pub const MOVE: Icon = outline("\u{e0a5}");
/// Around.
pub const TURN: Icon = outline("\u{e037}");
pub const SIZE: Icon = outline("\u{e6cf}");
pub const SKETCH: Icon = outline("\u{e3b3}"); // pencil-line
pub const GRID: Icon = outline("\u{e297}");
pub const SIGNS: Icon = outline("\u{e2dd}"); // lightbulb
pub const WORLD: Icon = outline("\u{e289}"); // globe
pub const SNAP: Icon = outline("\u{e681}"); // magnet
pub const LAYOUT: Icon = outline("\u{e6d7}");
/// A new sheet.
pub const NEW: Icon = duotone("\u{e236}", "\u{e237}");
/// An open folder.
pub const OPEN: Icon = duotone("\u{e256}", "\u{e257}");
pub const RECENT: Icon = duotone("\u{e1a0}", "\u{e1a1}");
/// A disk.
pub const SAVE: Icon = duotone("\u{e248}", "\u{e249}");
pub const SAVE_AS: Icon = duotone("\u{eaf4}", "\u{eaf5}");
pub const QUIT: Icon = duotone("\u{e42a}", "\u{e42b}");
/// Back in time.
pub const UNDO: Icon = duotone("\u{e08a}", "\u{e08b}");
/// Forwards in time.
pub const REDO: Icon = duotone("\u{e08c}", "\u{e08d}");
pub const CUT: Icon = duotone("\u{eae0}", "\u{eae1}");
/// Two sheets.
pub const COPY: Icon = duotone("\u{e1ca}", "\u{e1cb}");
pub const PASTE: Icon = duotone("\u{e196}", "\u{e197}");
/// One that is there twice.
pub const DUPLICATE: Icon = duotone("\u{e0f8}", "\u{e0f9}");
/// A pencil.
pub const RENAME: Icon = duotone("\u{e3b4}", "\u{e3b5}");
/// A bin with a body.
pub const BIN: Icon = duotone("\u{e4a6}", "\u{e4a7}");
pub const ALL: Icon = duotone("\u{e746}", "\u{e747}");
pub const NONE: Icon = duotone("\u{e69e}", "\u{e69f}");
pub const BALL: Icon = duotone("\u{ee66}", "\u{ee67}");
pub const CYLINDER: Icon = duotone("\u{e8fc}", "\u{e8fd}");
pub const CONE: Icon = duotone("\u{e4b0}", "\u{e4b1}");
pub const CAPSULE: Icon = duotone("\u{e700}", "\u{e701}");
pub const PLANE: Icon = duotone("\u{e45e}", "\u{e45f}");
/// Somebody who walks.
pub const PERSON: Icon = duotone("\u{e73a}", "\u{e73b}"); // person-simple-walk
/// Two footprints.
pub const FEET: Icon = duotone("\u{ea88}", "\u{ea89}");
pub const WEIGHT: Icon = duotone("\u{e0b6}", "\u{e0b7}"); // barbell
/// A link of a chain.
pub const CHAIN: Icon = duotone("\u{e2e2}", "\u{e2e3}"); // link
pub const EDGES: Icon = duotone("\u{e6ce}", "\u{e6cf}"); // bounding-box
pub const SPOT: Icon = duotone("\u{e246}", "\u{e247}");
pub const SHAPES: Icon = duotone("\u{e466}", "\u{e467}");
pub const GROUP: Icon = duotone("\u{e260}", "\u{e261}");
pub const POWER: Icon = duotone("\u{e3da}", "\u{e3db}");
pub const FROM_HERE: Icon = duotone("\u{ebe6}", "\u{ebe7}");
pub const SHOW: Icon = duotone("\u{e1d6}", "\u{e1d7}");
pub const EVERYTHING: Icon = duotone("\u{e626}", "\u{e627}");
pub const LOOK_FROM: Icon = duotone("\u{e1c8}", "\u{e1c9}");
pub const TO_TOP: Icon = duotone("\u{e08e}", "\u{e08f}");
pub const TO_BOTTOM: Icon = duotone("\u{e03e}", "\u{e03f}");
pub const TO_LEFT: Icon = duotone("\u{e058}", "\u{e059}");
pub const TO_RIGHT: Icon = duotone("\u{e06c}", "\u{e06d}");
pub const FORWARD: Icon = duotone("\u{e0a6}", "\u{e0a7}");
pub const TREE: Icon = duotone("\u{e67c}", "\u{e67d}");
pub const CONSOLE: Icon = duotone("\u{eae8}", "\u{eae9}");
/// Sliders.
pub const SETTINGS: Icon = duotone("\u{e434}", "\u{e435}");
pub const GAME: Icon = duotone("\u{e26e}", "\u{e26f}");
pub const KEYS: Icon = duotone("\u{e2d8}", "\u{e2d9}");
/// A cross in a circle.
pub const CLOSE: Icon = duotone("\u{e4f8}", "\u{e4f9}");
/// A flag.
pub const MARK: Icon = duotone("\u{e0e8}", "\u{e0e9}");
/// A plus with a body.
pub const ADD: Icon = duotone("\u{e3d6}", "\u{e3d7}");
pub const PANEL_ICON: Icon = duotone("\u{e5da}", "\u{e5db}"); // app-window
pub const LETTERS: Icon = duotone("\u{e48a}", "\u{e48b}"); // text-t
pub const CARET: Icon = duotone("\u{e7d8}", "\u{e7d9}"); // cursor-text
pub const POINTER: Icon = duotone("\u{e7c8}", "\u{e7c9}"); // cursor-click
/// A gauge.
pub const LEVEL: Icon = duotone("\u{e0c4}", "\u{e0c5}"); // battery-medium
/// Sliders.
pub const SLIDERS: Icon = duotone("\u{e434}", "\u{e435}"); // sliders-horizontal
pub const TOGGLE: Icon = duotone("\u{e676}", "\u{e677}"); // toggle-right
/// Lines of a list.
pub const LIST: Icon = outline("\u{e2f3}"); // list-bullets
pub const TILES: Icon = outline("\u{e465}"); // squares-four
/// A magnifier.
pub const SEARCH: Icon = outline("\u{e30d}"); // magnifying-glass
/// A cross.
pub const CROSS: Icon = outline("\u{e4f7}"); // x
pub const SUN: Icon = duotone("\u{e472}", "\u{e473}");
pub const MOVE_ICON: Icon = duotone("\u{e0a4}", "\u{e0a5}"); // arrows-out-cardinal
/// Mountains, for land.
pub const MOUNTAINS: Icon = duotone("\u{e7ae}", "\u{e7af}");
/// Waves, for something that gets even.
pub const WAVES: Icon = duotone("\u{e6de}", "\u{e6df}");
/// Two level lines, for even ground.
pub const LEVEL_GROUND: Icon = duotone("\u{e21c}", "\u{e21d}");
/// A triangle, for a way that goes up.
pub const RAMP: Icon = duotone("\u{e142}", "\u{e143}");
/// Stairs.
pub const STAIRS: Icon = duotone("\u{e8ec}", "\u{e8ed}");
/// A line without order.
pub const NOISE: Icon = duotone("\u{e802}", "\u{e803}");
/// An arrow that goes down.
pub const SLIDE: Icon = duotone("\u{e4ac}", "\u{e4ad}");
/// A cloud with rain.
pub const RAIN: Icon = duotone("\u{e1b4}", "\u{e1b5}");
/// A shovel.
pub const SHOVEL: Icon = duotone("\u{e9e6}", "\u{e9e7}");
/// A circle of dashes, for a hole.
pub const HOLE: Icon = duotone("\u{e602}", "\u{e603}");
/// A road that goes to the horizon.
pub const ROAD: Icon = duotone("\u{e838}", "\u{e839}");
/// Rivers and lakes.
pub const WATER: Icon = duotone("\u{e210}", "\u{e211}");
/// A stamp.
pub const STAMP: Icon = duotone("\u{ea48}", "\u{ea49}");
/// A small plant.
pub const PLANT: Icon = duotone("\u{ebae}", "\u{ebaf}");
/// A tree with a round crown.
pub const TREE_ICON: Icon = duotone("\u{e6da}", "\u{e6db}");
/// A leaf.
pub const LEAF: Icon = duotone("\u{e2da}", "\u{e2db}");
/// Two arrows that go around, for one in place of another.
pub const SWAP: Icon = duotone("\u{e83c}", "\u{e83d}");
pub const VIEWS: Icon = duotone("\u{e18c}", "\u{e18d}"); // circle-half
pub const STATISTICS: Icon = duotone("\u{e150}", "\u{e151}"); // chart-bar
pub const TRIANGLES: Icon = duotone("\u{e4b0}", "\u{e4b1}"); // triangle
pub const NEW_FOLDER: Icon = outline("\u{e259}");

/// Behind a row or tile that is selected. Faint, so that icons and names stand out.
pub const CHOSEN: Color = SELECTED.with_alpha(0.18);
/// Behind letters that a search has found.
pub const FOUND: Color = SELECTED.with_alpha(0.45);
/// Something runs.
pub const GO: Color = hex(0x5CD07A);
/// It waits.
pub const WAIT: Color = hex(0xFFB43D);
/// It can be stopped.
pub const HALT: Color = hex(0xF2555A);

/// Puts an icon before the name of an entry of a menu.
pub trait Pictured {
    /// Puts an icon there, in the colour of the text.
    fn icon(self, icon: Icon) -> Self;
    /// The same in a colour of its own.
    fn icon_in(self, icon: (Icon, Color)) -> Self;
}
fn picture(icon: Icon) -> impl FnMut(&mut PaintCx<'_>, astra::Rect, Color) + 'static {
    let mut text = IconText::default();
    move |cx, r, ink| text.paint(cx, icon, r.center(), 16., ink)
}
impl Pictured for astra::widgets::MenuEntry {
    fn icon(self, icon: Icon) -> Self {
        self.picture(None, picture(icon))
    }
    fn icon_in(self, (icon, color): (Icon, Color)) -> Self {
        self.picture(Some(color), picture(icon))
    }
}

/// The icon of a menu with things that a gem offers.
pub fn menu(name: &str) -> Icon {
    match name {
        "Interface" => PANEL_ICON,
        "Sound" => SOUND,
        _ => PART,
    }
}

/// The icon of a kind of part and its colour.
pub fn part(key: &str) -> (Icon, Color) {
    match key {
        "shape" => (MODEL, hex(0x9DB4C4)),
        "light" => (duotone("\u{e2dc}", "\u{e2dd}"), hex(0xFFE08A)), // lightbulb
        "sun" => (duotone("\u{e472}", "\u{e473}"), hex(0xFFB43D)),
        "camera" => (CAMERA, hex(0x4DB2FF)),
        "film" => (SCENE, hex(0x4DB2FF)),
        "effect" => (EFFECT, hex(0xFF9466)),
        "land" => (MOUNTAINS, hex(0x9BC46A)),
        "plants" => (PLANT, hex(0x9BC46A)),
        "material" => (PALETTE, hex(0xF2A65A)),
        "paint" => (BRUSH, hex(0xF2A65A)),
        "body" => (WEIGHT, hex(0xFF9466)),
        "character" => (PERSON, hex(0xFFD166)),
        "joint" => (CHAIN, hex(0xC9A6FF)),
        "collider" => (EDGES, hex(0x7BE08C)),
        "place" => (EDGES, hex(0x8FA3B8)),
        "panel" => (PANEL_ICON, hex(0x5CC8E8)),
        "text" => (LETTERS, hex(0x5CC8E8)),
        "button" => (POINTER, hex(0x5CC8E8)),
        "bar" => (LEVEL, hex(0x5CC8E8)),
        "slider" => (SLIDERS, hex(0x5CC8E8)),
        "switch" => (TOGGLE, hex(0x5CC8E8)),
        "field" => (CARET, hex(0x5CC8E8)),
        "picture" => (IMAGE, hex(0x5CC8E8)),
        "sound" => (SOUND, hex(0xF58FB8)),
        // Types have capital letters, and only scripts are types.
        _ if key.starts_with(char::is_uppercase) => (RUST, RUST_COLOR),
        _ => (PART, hex(0xB49CF5)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_font_has_every_icon() {
        let mut fonts = fonts();
        let all = [
            BRUSH, ERASER, LOGO, OBJECT, FOLDER, SCENE, MODEL, IMAGE, CODE, RUST, SOUND, EFFECT,
            PALETTE, GRAPH, FILE, PART, INFO, WARNING, ERROR, PLAY, PAUSE, STOP, STEP, PLUS, TRASH,
            EYE, EYE_OFF, DOWN, RIGHT, MORE, RESET, FIT, FULL, SMALL, MOVE, TURN, SIZE, GRID,
            SIGNS, WORLD, SNAP, LAYOUT, NEW_FOLDER, LIST, SEARCH, CROSS, TILES, NEW, OPEN, RECENT,
            SAVE, SAVE_AS, QUIT, UNDO, REDO, CUT, COPY, PASTE, DUPLICATE, RENAME, BIN, ALL, NONE,
            BALL, CYLINDER, CONE, CAPSULE, PLANE, PERSON, WEIGHT, CHAIN, EDGES, SPOT, SHAPES,
            GROUP, POWER, FROM_HERE, SHOW, EVERYTHING, LOOK_FROM, TO_TOP, TO_BOTTOM, TO_LEFT,
            TO_RIGHT, FORWARD, TREE, CONSOLE, SETTINGS, GAME, KEYS, CLOSE, MARK, ADD, PANEL_ICON,
            LETTERS, POINTER, LEVEL, SLIDERS, TOGGLE,
        ];
        let parts = ["light", "sun", "camera"].map(|key| part(key).0);
        for icon in all.into_iter().chain(parts) {
            for glyph in [icon.body, icon.lines]
                .into_iter()
                .filter(|g| !g.is_empty())
            {
                let text = TextCache::default().get(&mut fonts, glyph, &icon_style(20.));
                // Icons are as wide as the font is high.
                assert!((text.size().width - 20.).abs() < 0.1, "{glyph:?}");
            }
        }
    }
}
