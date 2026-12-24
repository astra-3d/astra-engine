//! The two pictures: the scene as it is edited, and the game as players see it.

use crate::document::Document;
use crate::hands::hands;
use crate::look;
use crate::panel::Home;
use crate::rows;
use crate::stage::{Counts, Running, Shot, Stage};
use astra::layout::{Extent, SizeHint};
use astra::render::GpuFrame;
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, KeyEvent, MeasureCx, PaintCx, Propagation, Widget,
};
use astra::viewport::Viewport;
use astra::widgets::TextCache;
use astra::{Color, ImeEvent, Key, NamedKey, Point, PointerButton, Rect};
use astra_engine_client::platform::{Stride, Typed};
use astra_engine_client::prelude::{Input, KeyCode, MouseButton};
use astra_engine_client::render::Shows;
use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

/// What the picture of the scene can show, with an icon, a name and an explanation.
pub const SHOWS: [(Shows, look::Icon, &str, &str); 5] = [
    (Shows::Light, look::SUN, "Light", "as in the game"),
    (
        Shows::Triangles,
        look::TRIANGLES,
        "Triangles",
        "one colour each",
    ),
    (Shows::Cells, look::SHAPES, "Cells", "up to 128 triangles"),
    (
        Shows::Detail,
        look::LEVEL,
        "Detail",
        "red is all, blue is little",
    ),
    (
        Shows::Moving,
        look::MOVE_ICON,
        "Moving",
        "orange is on its way",
    ),
];

/// Where one can look from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Front,
    Back,
    Left,
    Right,
    Above,
    Below,
}
impl Side {
    pub const ALL: [Self; 6] = [
        Self::Front,
        Self::Back,
        Self::Left,
        Self::Right,
        Self::Above,
        Self::Below,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Front => "The front",
            Self::Back => "The back",
            Self::Left => "The left",
            Self::Right => "The right",
            Self::Above => "Above",
            Self::Below => "Below",
        }
    }
    pub const fn icon(self) -> look::Icon {
        match self {
            Self::Front => look::FORWARD,
            Self::Back => look::FROM_HERE,
            Self::Left => look::TO_LEFT,
            Self::Right => look::TO_RIGHT,
            Self::Above => look::TO_TOP,
            Self::Below => look::TO_BOTTOM,
        }
    }
    /// The side at an end of the axis X, Y or Z.
    pub const fn along(axis: usize, positive: bool) -> Self {
        match (axis, positive) {
            (0, true) => Self::Right,
            (0, false) => Self::Left,
            (1, true) => Self::Above,
            (1, false) => Self::Below,
            (_, true) => Self::Front,
            (_, false) => Self::Back,
        }
    }
    pub fn look(self, document: Document) {
        let (yaw, pitch) = match self {
            Self::Front => (0., 0.),
            Self::Back => (PI, 0.),
            Self::Left => (-FRAC_PI_2, 0.),
            Self::Right => (FRAC_PI_2, 0.),
            // Straight down there would be no telling where the top is.
            Self::Above => (0., 1.55),
            Self::Below => (0., -1.55),
        };
        document
            .sight
            .eye
            .update(|eye| (eye.yaw, eye.pitch) = (yaw, pitch));
    }
}

fn draw(stage: &Arc<Mutex<Stage>>, shot: &Shot, frame: GpuFrame<'_>) {
    let mut stage = stage.lock().unwrap_or_else(PoisonError::into_inner);
    stage.draw(shot, frame);
}

/// The scene, with the panel of the mode that is on at its left.
pub fn scene_with_modes(document: Document) -> Element {
    let layout = document.layout;
    let names: Vec<_> = layout.own(Home::Mode).iter().map(|p| p.name()).collect();
    let bodies = names.iter().filter_map(|name| layout.body(document, name));
    let bodies: Vec<_> = bodies.map(|body| body.clip(true)).collect();
    let modes = Modes { document, names };
    Element::new(modes).children(bodies).child(scene(document))
}
struct Modes {
    document: Document,
    names: Vec<&'static str>,
}
impl Widget for Modes {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        const WIDE: f32 = 270.;
        let r = cx.rect();
        let mode = self.document.sight.mode.get();
        let split = r.x() + WIDE.min(r.width() / 2.);
        for (i, name) in self.names.iter().enumerate() {
            let is_on = mode == Some(name);
            let place = Rect::new(r.x(), r.y(), split, r.max.y);
            cx.place_child(i, if is_on { place } else { Rect::ZERO });
        }
        let left = if mode.is_some() { split } else { r.x() };
        cx.place_child(self.names.len(), Rect::new(left, r.y(), r.max.x, r.max.y));
    }
}

/// The scene with everything that lies over it.
fn scene(document: Document) -> Element {
    let stage = document.stage_arc();
    let picture = Viewport::new(
        "Scene",
        move |_| Shot {
            eye: Some(document.sight.eye.get()),
            grid: document.sight.grid.get(),
            selected: document.selection.get(),
            shown: document.shown.get(),
            shows: document.sight.shows.get(),
            settles: document.settles.get(),
            numbers: document.sight.numbers.get(),
        },
        move |shot: &Shot, frame: GpuFrame<'_>| draw(&stage, shot, frame),
    );
    let over = Over {
        document,
        is_game: false,
        text: TextCache::default(),
    };
    Element::new(over).children([
        Element::new(picture),
        Element::new(Sketches {
            document,
            is_game: false,
        }),
        hands(document),
        numbers(document, false),
    ])
}

/// The game, which hears the keys and the mouse while it runs.
pub fn game(document: Document) -> Element {
    let stage = document.stage_arc();
    // How wide the picture is, as pixels of the window and of the screen can differ.
    let wide = Arc::new(AtomicU32::new(0));
    let drawn = Arc::clone(&wide);
    let mut last: Option<Point> = None;
    let picture = Viewport::new(
        "Game",
        move |_| Shot {
            eye: None,
            grid: false,
            selected: vec![],
            shown: (document.shown.get()).wrapping_add(document.frames.get()),
            shows: Shows::Light,
            settles: 0,
            numbers: document.sight.numbers.get(),
        },
        move |shot: &Shot, frame: GpuFrame<'_>| {
            drawn.store(frame.target.width, Ordering::Relaxed);
            draw(&stage, shot, frame);
        },
    );
    let mut has_caret = false;
    let mut is_free = false;
    let picture = picture.on_event(move |cx, event| {
        let running = document.running.get_untracked();
        // Escape always gives the pointer back, until the next click.
        match event {
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => is_free = true,
            Event::PointerDown { .. } => is_free = false,
            _ => {}
        }
        let mut wants_lock = false;
        document.stage(|s| s.input(|input| wants_lock = input.wants_pointer_lock()));
        let has_lock = cx.has_pointer_lock();
        // It begins with something that the player does in the game, not with a pointer that
        // passes by.
        let is_act = matches!(event, Event::PointerDown { .. } | Event::PointerUp { .. })
            || matches!(event, Event::Key(_)) && !cx.modifiers().command();
        let is_lost = matches!(event, Event::FocusOut | Event::WindowFocusLost);
        let locks =
            running == Running::Yes && wants_lock && !is_free && !is_lost && (has_lock || is_act);
        if locks != has_lock {
            cx.lock_pointer(locks);
        }
        document.stage(|s| s.input(|input| input.set_pointer_locked(locks)));
        if running == Running::No {
            return Propagation::Continue;
        }
        let r = cx.rect();
        let scale = wide.load(Ordering::Relaxed) as f32 / r.width().max(1.);
        let mut typing = None;
        document.stage(|s| s.input(|input| typing = input.typing()));
        // Shortcuts are the editor's, also while a game runs, unless somebody writes in it.
        if matches!(event, Event::Key(_)) && cx.modifiers().command() && typing.is_none() {
            return Propagation::Continue;
        }
        if matches!(event, Event::PointerDown { .. }) {
            cx.request_focus();
        }
        // A game that waits hears no clicks, and with Alt they are never meant for it.
        if let Event::PointerDown {
            button: PointerButton::Primary,
            position,
            ..
        } = event
            && (running == Running::Paused || cx.modifiers().alt)
        {
            let middle = r.center();
            let x = (position.x - middle.x) / (r.width() / 2.).max(1.);
            let y = (middle.y - position.y) / (r.height() / 2.).max(1.);
            let shape = r.width() / r.height().max(1.);
            let found = document.stage(|s| s.pick([x, y], shape));
            document.select(found.into_iter().collect());
            // The same can be selected as before, only another one of its copies.
            let selected = document.selection.get_untracked();
            document.stage(|s| s.watch(&selected));
            return Propagation::Stop;
        }
        let before = last;
        if let Some(p) = event.position() {
            last = Some(p);
        }
        let heard = document.stage(|s| {
            let mut heard = false;
            s.input(|input| {
                let size = [r.width(), r.height()].map(|side| (side * scale).round() as u32);
                input.set_view_size(size);
                heard = feed(input, event, r, scale, before);
            });
            heard
        });
        // Windows for choosing letters open where the game has its caret.
        if typing.is_some() || has_caret {
            has_caret = typing.is_some();
            cx.set_text_input(typing.map(|[x, y, wide, high]| {
                let [x, y, wide, high] = [x, y, wide, high].map(|v| v / scale.max(1e-6));
                Rect::from_xywh(r.x() + x, r.y() + y, wide, high)
            }));
        }
        if heard {
            Propagation::Stop
        } else {
            Propagation::Continue
        }
    });
    let over = Over {
        document,
        is_game: true,
        text: TextCache::default(),
    };
    Element::new(over).children([
        picture.into(),
        Element::new(Sketches {
            document,
            is_game: true,
        }),
        numbers(document, true),
        Element::new(Thoughts {
            document,
            texts: vec![],
        }),
    ])
}

/// Hands an event to the game. Says whether it was one for it.
fn feed(input: &mut Input, event: &Event, r: Rect, scale: f32, last: Option<Point>) -> bool {
    let place = |p: Point| [(p.x - r.x()) * scale, (p.y - r.y()) * scale];
    let button = |b: &PointerButton| match b {
        PointerButton::Primary => Some(MouseButton::Left),
        PointerButton::Secondary => Some(MouseButton::Right),
        PointerButton::Middle => Some(MouseButton::Middle),
        _ => None,
    };
    // Coming back to the window does not tell the panel, which had the focus all the time.
    if matches!(event, Event::PointerDown { .. } | Event::Key(_)) {
        input.set_focus(true);
    }
    if let Some(p) = event.position() {
        input.set_pointer(Some(place(p)));
    }
    match event {
        Event::PointerMove { position } => {
            if let Some(last) = last {
                let by = *position - last;
                input.add_motion([by.x * scale, by.y * scale]);
            }
        }
        Event::PointerMotion { delta } => input.add_motion([delta.x, delta.y]),
        Event::PointerDown { button: b, .. } => {
            if let Some(b) = button(b) {
                input.set_button(b, true);
            }
        }
        Event::PointerUp { button: b, .. } => {
            if let Some(b) = button(b) {
                input.set_button(b, false);
            }
        }
        Event::PointerLeave => input.set_pointer(None),
        Event::Scroll { delta, .. } => input.add_scroll([0., delta.zoom_steps()]),
        Event::Key(k) => {
            let typed = k.pressed.then(|| typed(k)).flatten();
            let has_typed = typed.is_some();
            if let Some(typed) = typed {
                input.add_typed(typed);
            }
            match key(&k.key) {
                Some(key) if !k.repeat => input.set_key(key, k.pressed),
                Some(_) => {}
                None => return has_typed && input.is_typing(),
            }
        }
        Event::Ime(ime) => input.add_typed(match ime {
            ImeEvent::Commit(text) => Typed::Text(text.clone()),
            ImeEvent::Preedit { text, cursor } => {
                Typed::Composing(text.clone(), cursor.map(|(_, end)| end))
            }
            ImeEvent::Disabled => Typed::Composing(String::new(), None),
            ImeEvent::Enabled => return true,
        }),
        Event::FocusIn => {
            input.set_focus(true);
            return false;
        }
        Event::FocusOut | Event::WindowFocusLost => {
            input.release_all();
            input.set_focus(false);
            return false;
        }
        _ => return false,
    }
    true
}
/// What a pressed key means for a text of the game.
fn typed(k: &KeyEvent) -> Option<Typed> {
    let is_mac = cfg!(target_os = "macos");
    let held = k.modifiers;
    let shift = held.shift;
    let command = held.command() && (is_mac || !held.alt);
    match &k.key {
        Key::Named(NamedKey::Space) => {}
        Key::Named(named) => {
            let is_once = matches!(named, NamedKey::Enter | NamedKey::Escape | NamedKey::Tab);
            if is_once && k.repeat {
                return None;
            }
            let stride = match (is_mac, command, held.alt) {
                (true, true, _) => Stride::Line,
                (true, _, true) | (false, true, _) => Stride::Word,
                _ => Stride::Letter,
            };
            let key = key(&k.key)?;
            return Some(Typed::Key { key, shift, stride });
        }
        Key::Character(letter) if command => {
            let letter = letter.chars().next()?.to_ascii_lowercase();
            return Some(Typed::Shortcut(letter, shift));
        }
        _ => {}
    }
    let text = k.text.as_ref().filter(|_| !command)?;
    let is_text = !text.is_empty() && !text.chars().any(char::is_control);
    is_text.then(|| Typed::Text(text.clone()))
}

/// The place of a key on a US keyboard. The window only tells which letter it types, so on
/// other layouts some keys are elsewhere than in the finished game.
fn key(key: &Key) -> Option<KeyCode> {
    use KeyCode::*;
    Some(match key {
        Key::Character(text) => {
            let letter = text.chars().next()?.to_ascii_lowercase();
            match letter {
                'a' => KeyA,
                'b' => KeyB,
                'c' => KeyC,
                'd' => KeyD,
                'e' => KeyE,
                'f' => KeyF,
                'g' => KeyG,
                'h' => KeyH,
                'i' => KeyI,
                'j' => KeyJ,
                'k' => KeyK,
                'l' => KeyL,
                'm' => KeyM,
                'n' => KeyN,
                'o' => KeyO,
                'p' => KeyP,
                'q' => KeyQ,
                'r' => KeyR,
                's' => KeyS,
                't' => KeyT,
                'u' => KeyU,
                'v' => KeyV,
                'w' => KeyW,
                'x' => KeyX,
                'y' => KeyY,
                'z' => KeyZ,
                '0' => Digit0,
                '1' => Digit1,
                '2' => Digit2,
                '3' => Digit3,
                '4' => Digit4,
                '5' => Digit5,
                '6' => Digit6,
                '7' => Digit7,
                '8' => Digit8,
                '9' => Digit9,
                ' ' => Space,
                '-' => Minus,
                '=' | '+' => Equal,
                ',' => Comma,
                '.' => Period,
                '/' => Slash,
                ';' => Semicolon,
                '\'' => Quote,
                '[' => BracketLeft,
                ']' => BracketRight,
                '\\' => Backslash,
                '`' => Backquote,
                _ => return None,
            }
        }
        Key::Named(named) => match named {
            NamedKey::Enter => Enter,
            NamedKey::Tab => Tab,
            NamedKey::Space => Space,
            NamedKey::Escape => Escape,
            NamedKey::Backspace => Backspace,
            NamedKey::Delete => Delete,
            NamedKey::Insert => Insert,
            NamedKey::ArrowLeft => ArrowLeft,
            NamedKey::ArrowRight => ArrowRight,
            NamedKey::ArrowUp => ArrowUp,
            NamedKey::ArrowDown => ArrowDown,
            NamedKey::Home => Home,
            NamedKey::End => End,
            NamedKey::PageUp => PageUp,
            NamedKey::PageDown => PageDown,
            NamedKey::Shift => ShiftLeft,
            NamedKey::Control => ControlLeft,
            NamedKey::Alt => AltLeft,
            NamedKey::F1 => F1,
            NamedKey::F2 => F2,
            NamedKey::F3 => F3,
            NamedKey::F4 => F4,
            NamedKey::F5 => F5,
            NamedKey::F6 => F6,
            NamedKey::F7 => F7,
            NamedKey::F8 => F8,
            NamedKey::F9 => F9,
            NamedKey::F10 => F10,
            NamedKey::F11 => F11,
            NamedKey::F12 => F12,
            _ => return None,
        },
        _ => return None,
    })
}

/// Lines that scripts draw, over the game or the scene. The pointer goes through them.
struct Sketches {
    document: Document,
    is_game: bool,
}
impl Widget for Sketches {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let document = self.document;
        let r = cx.rect();
        if r.is_empty() || !document.sight.sketch.get() {
            return;
        }
        let _ = document.shown.get();
        let shape = r.width() / r.height();
        let lines = if self.is_game {
            let _ = document.frames.get();
            document.stage(|s| s.sketch(shape))
        } else {
            let (eye, selected) = (document.sight.eye.get(), document.selection.get());
            document.stage(|s| s.sketch_scene(eye, &selected, shape))
        };
        let middle = r.center();
        let at = |[x, y]: [f32; 2]| {
            Point::new(
                middle.x + x * r.width() / 2.,
                middle.y - y * r.height() / 2.,
            )
        };
        cx.list().push_clip(r);
        for ([a, b], color) in lines {
            // Far outside, lines would only cost time.
            if [a, b].iter().flatten().all(|v| v.abs() < 50.) {
                cx.list().line(
                    at(a),
                    at(b),
                    1.5,
                    Color::rgba(color.0[0], color.0[1], color.0[2], 1.),
                );
            }
        }
        cx.list().pop_clip();
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}

/// What the selected one of the running game thinks, over the picture. The pointer goes through.
struct Thoughts {
    document: Document,
    texts: Vec<[TextCache; 2]>,
}
impl Widget for Thoughts {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let document = self.document;
        let r = cx.rect();
        if r.is_empty() || !document.sight.sketch.get() {
            return;
        }
        let _ = (document.frames.get(), document.selection.get());
        let Some((name, said)) = document.stage(|s| s.thoughts()) else {
            return;
        };
        let wide = (r.width() - 22.).min(300.);
        let high = said.len() as f32 * 19. + 33.;
        let back = Rect::from_xywh(r.x() + 11., r.max.y - high - 11., wide, high);
        if wide < 120. || back.y() < r.y() {
            return;
        }
        cx.list().fill_rounded_rect(back, 5., look::CARD);
        self.texts.resize_with(said.len() + 1, Default::default);
        let (left, right) = (back.x() + 10., back.max.x - 10.);
        let mut middle = back.y() + 15.5;
        rows::line(
            cx,
            &mut self.texts[0][0],
            &name,
            [left, right],
            middle,
            look::TITLE,
        );
        middle += 2.;
        for ((name, value), [a, b]) in said.iter().zip(&mut self.texts[1..]) {
            middle += 19.;
            let column = left + 74.;
            rows::line(cx, a, name, [left, column - 6.], middle, look::LABEL);
            rows::line(cx, b, value, [column, right], middle, look::TITLE);
        }
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}

/// Numbers about the picture, over it. The pointer goes through them.
struct Numbers {
    document: Document,
    is_game: bool,
    texts: Vec<[TextCache; 2]>,
}
fn numbers(document: Document, is_game: bool) -> Element {
    Element::new(Numbers {
        document,
        is_game,
        texts: vec![],
    })
}
/// A number that can be read at a glance.
fn short(n: f64) -> String {
    match n {
        n if n >= 1e9 => format!("{:.2} billion", n / 1e9),
        n if n >= 1e6 => format!("{:.2} million", n / 1e6),
        n if n >= 1e4 => format!("{:.0} thousand", n / 1e3),
        n => format!("{n:.0}"),
    }
}
/// What the numbers say, with empty lines between groups.
fn lines(counts: &Counts) -> Vec<(String, String)> {
    let line = |name: &str, value: String| (name.to_owned(), value);
    let mut all = vec![];
    if let Some(end) = counts.passes.iter().map(|(_, t)| t[1]).reduce(f64::max) {
        all.push(line("All of the GPU", format!("{end:.2} ms")));
        let long = counts.passes.iter().filter(|(_, [a, b])| b - a >= 0.05);
        all.extend(long.map(|(name, [a, b])| {
            let (first, rest) = name.split_at(1);
            let name = first.to_uppercase() + rest;
            line(&name, format!("{:.2} ms", b - a))
        }));
    }
    let s = &counts.regolith;
    if s.mesh_bytes > 0 {
        let whole = s.whole as f64;
        let drawn = f64::from(s.triangles);
        let bytes = (s.mesh_bytes + s.frame_bytes) as f64 / f64::from(1 << 20);
        if !all.is_empty() {
            all.push(line("", String::new()));
        }
        all.push(line("Regolith models", short(f64::from(s.instances))));
        all.push(line("Triangles in files", short(whole)));
        all.push(line("Triangles drawn", short(drawn)));
        all.push(line("Cells drawn", short(f64::from(s.cells))));
        all.push(line("Cells tested", short(f64::from(s.tested))));
        all.push(line("Off by at most", format!("{:.2} pixels", s.pixels)));
        all.push(line("Memory", format!("{bytes:.0} MB")));
    }
    all
}
impl Widget for Numbers {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let document = self.document;
        let r = cx.rect();
        if r.is_empty() || !document.sight.numbers.get() {
            return;
        }
        for round in [document.pulse, document.shown, document.settles] {
            let _ = round.get();
        }
        let lines = lines(&document.stage(|s| s.counts(self.is_game)));
        let count = |empty| lines.iter().filter(|l| l.0.is_empty() == empty).count() as f32;
        let high = count(false) * 19. + count(true) * 9. + 12.;
        // Beside the tools of the scene.
        let left = r.x() + if self.is_game { 11. } else { 51. };
        let back = Rect::from_xywh(left, r.y() + 11., 236., high);
        if lines.is_empty() || back.max.x > r.max.x || back.max.y > r.max.y {
            return;
        }
        cx.list().fill_rounded_rect(back, 5., look::CARD);
        self.texts.resize_with(lines.len(), Default::default);
        let mut y = back.y() + 6.;
        for ((name, value), [a, b]) in lines.iter().zip(&mut self.texts) {
            if name.is_empty() {
                y += 9.;
                continue;
            }
            let right = back.max.x - 10.;
            let wide = look::width(value).ceil();
            let middle = y + 9.5;
            let room = [back.x() + 10., right - wide - 8.];
            rows::line(cx, a, name, room, middle, look::LABEL);
            rows::line(
                cx,
                b,
                value,
                [right - wide, right + 2.],
                middle,
                look::TITLE,
            );
            y += 19.;
        }
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}

struct Over {
    document: Document,
    is_game: bool,
    text: TextCache,
}
impl Widget for Over {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        for i in 0..cx.child_count() {
            cx.place_child(i, r);
        }
        if !self.is_game {
            self.document.sight.area.set_if_changed(r);
        }
        let _ = self.document.shown.get();
        // Below its children nothing of the text would be seen, so the picture makes room.
        let is_empty = self.is_game && !self.document.stage(Stage::has_camera);
        if is_empty {
            cx.place_child(0, Rect::ZERO);
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::CANVAS);
        let _ = self.document.shown.get();
        let _ = self.document.frames.get();
        let trouble = self.document.stage(|s| s.trouble().map(String::from));
        let no_camera = self.is_game && !self.document.stage(Stage::has_camera);
        let text = match trouble {
            Some(trouble) => trouble,
            None if no_camera => "Nothing takes a picture. Add a camera to the scene.".into(),
            None => return,
        };
        let wide = look::width(&text).min(r.width() - 20.);
        let left = r.center().x - wide / 2.;
        let room = [left, r.max.x - 10.];
        rows::line(cx, &mut self.text, &text, room, r.center().y, look::LABEL);
    }
    fn event(&mut self, _: &mut EventCx<'_>, _: &Event) -> Propagation {
        Propagation::Continue
    }
}
