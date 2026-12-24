//! Lines with keys and blocks over time.

use std::collections::BTreeSet;

use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, signal, untrack};
use astra::render::Border;
use astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::TextCache;
use astra::{Color, CursorIcon, Key, NamedKey, Point, PointerButton, Rect};

use crate::look::{self, Icon, IconText};
use crate::rows;

/// How high a line is, and the numbers above them.
const HIGH: f32 = 24.;
const RULER: f32 = 24.;
/// Room for the names.
const NAMES: f32 = 168.;
/// Room beside the first and the last moment.
const SIDE: f32 = 14.;
/// How near the pointer has to be to a key or an edge.
const NEAR: f32 = 7.;

/// How a key looks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Form {
    /// A diamond.
    #[default]
    Diamond,
    /// A ball.
    Ball,
    /// A square.
    Square,
}

/// Something on a [`Line`].
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Its number, that no other one of the line has.
    pub id: u32,
    /// When it is, in seconds.
    pub at: f32,
    /// How long it is. A key has 0, and everything else is a block.
    pub long: f32,
    /// What is written on a block.
    pub name: String,
    /// The colour.
    pub ink: Color,
    /// How a key looks.
    pub form: Form,
}

/// A line of the timeline.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    /// What it is, for no other line.
    pub id: String,
    /// What a person reads.
    pub name: String,
    /// A picture in front of the name, with its colour.
    pub icon: Option<(Icon, Color)>,
    /// What is on it.
    pub items: Vec<Item>,
}

/// An item: the line, and its number.
pub type Mark = (String, u32);

/// What somebody does on the timeline.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// Goes to a time.
    Seek(f32),
    /// Takes hold of the chosen items, before they are shifted or stretched.
    Grab,
    /// Moves them by so many seconds from where they were when they were grabbed.
    Shift(f32),
    /// Moves the end of a block, or its beginning if it is true, to a time.
    Stretch(Mark, bool, f32),
    /// Lets go of them.
    Drop,
    /// Takes the chosen items away.
    Remove,
    /// Remembers the chosen items.
    Copy,
    /// Puts what is remembered to the time that is shown.
    Paste,
    /// Wants something new on a line, at a time.
    Add(String, f32),
    /// Plays, or stops doing so.
    Play,
}

/// What a timeline shows and what is chosen on it. Copies are the same one.
#[derive(Clone, Copy)]
pub struct Sheet {
    /// The time that is shown.
    pub time: Signal<f32>,
    /// The items that are chosen.
    pub chosen: Signal<BTreeSet<Mark>>,
    /// The line that is chosen.
    pub line: Signal<Option<String>>,
    /// From when to when it is seen, as parts of the whole.
    view: Signal<[f32; 2]>,
    down: Signal<f32>,
}

impl Default for Sheet {
    fn default() -> Self {
        Self {
            time: signal(0.),
            chosen: signal(BTreeSet::new()),
            line: signal(None),
            view: signal([0., 1.]),
            down: signal(0.),
        }
    }
}

impl Sheet {
    /// Shows everything again, from the beginning, with nothing chosen.
    pub fn reset(self) {
        self.time.set(0.);
        self.chosen.set(BTreeSet::new());
        self.line.set(None);
        self.view.set([0., 1.]);
        self.down.set(0.);
    }

    /// The timeline. `seconds` is how long the whole is; `act` does what somebody wants.
    pub fn element(
        self,
        name: &'static str,
        seconds: impl Fn() -> f32 + 'static,
        lines: impl Fn() -> Vec<Line> + 'static,
        act: impl Fn(Act) + 'static,
    ) -> Element {
        Element::new(Timeline {
            sheet: self,
            name,
            seconds: Box::new(seconds),
            lines: Box::new(lines),
            act: Box::new(act),
            held: Held::Nothing,
            numbers: Vec::new(),
            texts: Vec::new(),
            icons: Vec::new(),
        })
        .clip(true)
    }
}

/// Times are easier to read in files with short numbers.
fn rounded(time: f32) -> f32 {
    (time * 100.).round() / 100.
}

#[derive(Clone, Debug, PartialEq)]
enum Held {
    Nothing,
    Time,
    /// Items: where the pointer took them, the time of the one under it, and if they have moved.
    Items(f32, f32, bool),
    Edge(Mark, bool),
    /// A rectangle that chooses, and what was chosen before it.
    Area(Point, Point, BTreeSet<Mark>),
}

/// What is under the pointer.
enum Under {
    Item(Mark, f32),
    Edge(Mark, bool),
}

struct Timeline {
    sheet: Sheet,
    name: &'static str,
    seconds: Box<dyn Fn() -> f32>,
    lines: Box<dyn Fn() -> Vec<Line>>,
    act: Box<dyn Fn(Act)>,
    held: Held,
    numbers: Vec<TextCache>,
    texts: Vec<Vec<TextCache>>,
    icons: Vec<IconText>,
}

/// From times to places in the window, and back.
#[derive(Clone, Copy)]
struct Scale {
    rect: Rect,
    from: f32,
    /// Pixels for a second.
    wide: f32,
    down: f32,
}

impl Scale {
    fn left(self) -> f32 {
        self.rect.x() + NAMES
    }
    fn x(self, time: f32) -> f32 {
        self.left() + SIDE + (time - self.from) * self.wide
    }
    fn time(self, x: f32) -> f32 {
        self.from + (x - self.left() - SIDE) / self.wide
    }
    fn row(self, i: usize) -> Rect {
        let top = self.rect.y() + RULER - self.down + i as f32 * HIGH;
        Rect::from_xywh(self.rect.x(), top, self.rect.width(), HIGH)
    }
    fn line(self, y: f32) -> Option<usize> {
        let i = (y - self.rect.y() - RULER + self.down) / HIGH;
        (y > self.rect.y() + RULER && i >= 0.).then_some(i as usize)
    }
    fn block(self, i: usize, item: &Item) -> Rect {
        let row = self.row(i);
        let (from, to) = (self.x(item.at), self.x(item.at + item.long));
        Rect::new(from, row.y() + 2., to.max(from + 3.), row.max.y - 2.)
    }
}

impl Timeline {
    /// Follows what is seen.
    fn scale(&self, rect: Rect) -> Scale {
        let seconds = (self.seconds)().max(0.01);
        let [from, to] = self.sheet.view.get();
        let room = (rect.width() - NAMES - 2. * SIDE).max(1.);
        Scale {
            rect,
            from: from * seconds,
            wide: room / ((to - from).max(1e-4) * seconds),
            down: self.sheet.down.get(),
        }
    }

    fn under(&self, scale: Scale, at: Point) -> Option<Under> {
        let i = scale.line(at.y)?;
        let line = (self.lines)().into_iter().nth(i)?;
        if at.x < scale.left() {
            return None;
        }
        let mark = |item: &Item| (line.id.clone(), item.id);
        let keys = line.items.iter().filter(|item| item.long <= 0.);
        let keys = keys.map(|item| ((scale.x(item.at) - at.x).abs(), item));
        let near = keys.filter(|(far, _)| *far < NEAR);
        if let Some((_, item)) = near.min_by(|a, b| a.0.total_cmp(&b.0)) {
            return Some(Under::Item(mark(item), item.at));
        }
        // The last one is drawn above the others.
        let blocks = line.items.iter().rev().filter(|item| item.long > 0.);
        for item in blocks {
            let block = scale.block(i, item);
            // Small blocks can still be taken in their middle.
            let edge = NEAR.min(block.width() / 4.);
            if at.x >= block.x() - 2. && at.x <= block.max.x + 2. {
                return Some(if at.x < block.x() + edge {
                    Under::Edge(mark(item), true)
                } else if at.x > block.max.x - edge {
                    Under::Edge(mark(item), false)
                } else {
                    Under::Item(mark(item), item.at)
                });
            }
        }
        None
    }

    /// The items in a rectangle.
    fn within(&self, scale: Scale, area: Rect) -> BTreeSet<Mark> {
        let mut all = BTreeSet::new();
        for (i, line) in (self.lines)().iter().enumerate() {
            let row = scale.row(i);
            if row.max.y < area.y() || row.y() > area.max.y {
                continue;
            }
            let inside = line.items.iter().filter(|item| {
                scale.x(item.at) <= area.max.x && scale.x(item.at + item.long) >= area.x()
            });
            all.extend(inside.map(|item| (line.id.clone(), item.id)));
        }
        all
    }

    /// A time beside the pointer. It keeps to the time that is shown if that is near.
    fn near(&self, scale: Scale, time: f32) -> f32 {
        let now = self.sheet.time.get();
        if (now - time).abs() * scale.wide < NEAR {
            return now;
        }
        rounded(time.clamp(0., (self.seconds)()))
    }

    fn seek(&self, scale: Scale, x: f32) {
        let time = rounded(scale.time(x).clamp(0., (self.seconds)()));
        (self.act)(Act::Seek(time));
    }

    fn zoom(&self, scale: Scale, x: f32, steps: f32) {
        let seconds = (self.seconds)().max(0.01);
        let at = (scale.time(x) / seconds).clamp(0., 1.);
        let [from, to] = self.sheet.view.get();
        let much = 0.85_f32.powf(steps).max(0.02 / (to - from));
        let long = ((to - from) * much).min(1.);
        let from = (at - (at - from) * much).clamp(0., 1. - long);
        self.sheet.view.set_if_changed([from, from + long]);
    }

    fn scroll(&self, r: Rect, by: [f32; 2]) {
        let [from, to] = self.sheet.view.get();
        let long = to - from;
        let along = by[0] / (r.width() - NAMES).max(1.) * long;
        let from = (from - along).clamp(0., 1. - long);
        self.sheet.view.set_if_changed([from, from + long]);
        let all = (self.lines)().len() as f32 * HIGH + RULER + 8.;
        let most = (all - r.height()).max(0.);
        let down = (self.sheet.down.get() - by[1]).clamp(0., most);
        self.sheet.down.set_if_changed(down);
    }

    fn paint_ruler(&mut self, cx: &mut PaintCx<'_>, scale: Scale) {
        let r = scale.rect;
        let steps = [0.05, 0.1, 0.2, 0.5, 1., 2., 5., 10., 30., 60., 300.];
        let step = steps.into_iter().find(|s| s * scale.wide > 46.);
        let step = step.unwrap_or(600.);
        let first = (scale.from / step).ceil().max(0.) as usize;
        let last = scale.time(r.max.x).min((self.seconds)() + 1e-3);
        let count = ((last / step).floor() as usize + 1).saturating_sub(first);
        self.numbers.resize_with(count, TextCache::default);
        for (i, cache) in self.numbers.iter_mut().enumerate() {
            let time = (first + i) as f32 * step;
            let x = scale.x(time).round();
            let line = Rect::new(x, r.y() + RULER, x + 1., r.max.y);
            cx.list().fill_rect(line, look::CANVAS);
            let digits = if step < 0.1 {
                2
            } else {
                usize::from(step < 1.)
            };
            let text = format!("{time:.digits$}");
            let left = x - look::width(&text) / 2.;
            let middle = r.y() + RULER / 2.;
            rows::line(cx, cache, &text, [left, r.max.x], middle, look::LABEL);
        }
        let end = scale.x((self.seconds)()).max(scale.left());
        if end < r.max.x {
            let after = Rect::new(end, r.y() + RULER, r.max.x, r.max.y);
            cx.list().fill_rect(after, look::CARD.with_alpha(0.6));
        }
    }

    fn paint_items(
        cx: &mut PaintCx<'_>,
        scale: Scale,
        (i, line): (usize, &Line),
        chosen: &BTreeSet<Mark>,
        texts: &mut [TextCache],
    ) {
        let middle = scale.row(i).center().y;
        // Keys lie over blocks.
        let blocks = line.items.iter().zip(texts);
        for (item, cache) in blocks.filter(|(item, _)| item.long > 0.) {
            let block = scale.block(i, item);
            if block.max.x < scale.left() || block.x() > scale.rect.max.x {
                continue;
            }
            let is_chosen = chosen.contains(&(line.id.clone(), item.id));
            let ground = item.ink.mix(look::CARD, 0.55);
            cx.list().fill_rounded_rect(block, 3., ground);
            let edge = if is_chosen { Color::WHITE } else { item.ink };
            cx.list()
                .stroke_rounded_rect(block, 3., Border::new(1., edge));
            let left = (block.x() + 7.).max(scale.left() + 4.);
            if block.max.x - left > 14. {
                let room = [left, block.max.x - 5.];
                rows::line(cx, cache, &item.name, room, middle, Color::WHITE);
            }
        }
        for item in line.items.iter().filter(|item| item.long <= 0.) {
            let x = scale.x(item.at);
            let is_chosen = chosen.contains(&(line.id.clone(), item.id));
            let ink = if is_chosen { Color::WHITE } else { item.ink };
            let ball = |half: f32| Rect::new(x - half, middle - half, x + half, middle + half);
            match item.form {
                Form::Square => cx.list().fill_rounded_rect(ball(4.), 1., ink),
                Form::Ball => cx.list().fill_rounded_rect(ball(4.5), 4.5, ink),
                Form::Diamond => {
                    // A thick line from the left corner to the right one, in thin slices.
                    for j in -5_i8..=5 {
                        let half = 5.5 - f32::from(j.unsigned_abs());
                        let y = middle + f32::from(j);
                        let slice = Rect::new(x - half, y - 0.5, x + half, y + 0.5);
                        cx.list().fill_rect(slice, ink);
                    }
                }
            }
        }
    }

    fn press(&mut self, cx: &mut EventCx<'_>, scale: Scale, at: Point, clicks: u8) {
        let adds = cx.modifiers().shift || cx.modifiers().command();
        let sheet = self.sheet;
        if at.y < scale.rect.y() + RULER {
            if at.x >= scale.left() {
                self.held = Held::Time;
                self.seek(scale, at.x);
            }
            return;
        }
        let line = scale.line(at.y);
        let line = line.and_then(|i| (self.lines)().into_iter().nth(i));
        if let Some(line) = &line {
            sheet.line.set_if_changed(Some(line.id.clone()));
        }
        if at.x < scale.left() {
            return;
        }
        match self.under(scale, at) {
            Some(Under::Item(mark, time)) => {
                let is_chosen = sheet.chosen.with(|c| c.contains(&mark));
                if adds {
                    sheet.chosen.update(|c| {
                        if !c.remove(&mark) {
                            c.insert(mark);
                        }
                    });
                } else if !is_chosen {
                    sheet.chosen.set(BTreeSet::from([mark]));
                }
                self.held = Held::Items(at.x, time, false);
                (self.act)(Act::Grab);
            }
            Some(Under::Edge(mark, is_start)) => {
                sheet.chosen.set(BTreeSet::from([mark.clone()]));
                self.held = Held::Edge(mark, is_start);
                (self.act)(Act::Grab);
            }
            None if clicks == 2 => {
                if let Some(line) = line {
                    let time = self.near(scale, scale.time(at.x));
                    (self.act)(Act::Add(line.id, time));
                }
            }
            None => {
                let before = if adds {
                    sheet.chosen.get()
                } else {
                    BTreeSet::new()
                };
                self.held = Held::Area(at, at, before);
            }
        }
    }

    fn pull(&mut self, cx: &mut EventCx<'_>, scale: Scale, at: Point) -> Propagation {
        match self.held.clone() {
            Held::Nothing => {
                match self.under(scale, at) {
                    Some(Under::Edge(..)) => cx.set_cursor(CursorIcon::ResizeHorizontal),
                    Some(Under::Item(..)) => cx.set_cursor(CursorIcon::Grab),
                    None => {}
                }
                return Propagation::Continue;
            }
            Held::Time => self.seek(scale, at.x),
            Held::Items(from, time, moved) => {
                // Hands shake a little when they click.
                if moved || (at.x - from).abs() > 3. {
                    self.held = Held::Items(from, time, true);
                    let to = self.near(scale, time + (at.x - from) / scale.wide);
                    (self.act)(Act::Shift(to - time));
                }
            }
            Held::Edge(mark, is_start) => {
                cx.set_cursor(CursorIcon::ResizeHorizontal);
                let to = self.near(scale, scale.time(at.x));
                (self.act)(Act::Stretch(mark, is_start, to));
            }
            Held::Area(from, _, before) => {
                let area = Rect::new(
                    from.x.min(at.x),
                    from.y.min(at.y),
                    from.x.max(at.x),
                    from.y.max(at.y),
                );
                let mut chosen = self.within(scale, area);
                chosen.extend(before.iter().cloned());
                self.sheet.chosen.set_if_changed(chosen);
                self.held = Held::Area(from, at, before);
                cx.request_paint();
            }
        }
        Propagation::Stop
    }

    fn release(&mut self, cx: &mut EventCx<'_>, scale: Scale) {
        match std::mem::replace(&mut self.held, Held::Nothing) {
            Held::Items(..) | Held::Edge(..) => (self.act)(Act::Drop),
            Held::Area(from, to, before) => {
                // A click beside everything goes there.
                if (from.x - to.x).abs() + (from.y - to.y).abs() < 4. {
                    self.sheet.chosen.set_if_changed(before);
                    self.seek(scale, from.x);
                }
                cx.request_paint();
            }
            _ => {}
        }
    }
}

impl Widget for Timeline {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::BAR);
        if r.is_empty() {
            return;
        }
        let (scale, lines) = (self.scale(r), (self.lines)());
        self.paint_ruler(cx, scale);
        self.texts.resize_with(lines.len(), Vec::new);
        self.icons.resize_with(lines.len(), IconText::default);
        let (chosen, own) = (self.sheet.chosen.get(), self.sheet.line.get());
        cx.list()
            .push_clip(Rect::new(r.x(), r.y() + RULER, r.max.x, r.max.y));
        for (i, line) in lines.iter().enumerate() {
            let row = scale.row(i);
            // One more, for the name of the line.
            self.texts[i].resize_with(line.items.len() + 1, TextCache::default);
            if row.max.y < r.y() + RULER || row.y() > r.max.y {
                continue;
            }
            let is_own = own.as_ref() == Some(&line.id);
            if is_own {
                cx.list().fill_rect(row, look::CHOSEN);
            }
            let under = Rect::new(row.x(), row.max.y - 1., row.max.x, row.max.y);
            cx.list().fill_rect(under, look::CANVAS.with_alpha(0.6));
            let (texts, name) = self.texts[i].split_at_mut(line.items.len());
            Self::paint_items(cx, scale, (i, line), &chosen, texts);
            // The names lie over what has been scrolled below them.
            let names = Rect::new(row.x(), row.y(), scale.left(), row.max.y - 1.);
            cx.list().fill_rect(names, look::BAR);
            if is_own {
                cx.list().fill_rect(names, look::CHOSEN);
            }
            let mut left = r.x() + 12.;
            if let Some((icon, ink)) = line.icon {
                let at = Point::new(left + 7., row.center().y);
                self.icons[i].paint(cx, icon, at, 15., ink);
                left += 21.;
            }
            let ink = if is_own {
                look::TITLE
            } else {
                look::TITLE.mix(look::LABEL, 0.4)
            };
            let room = [left, scale.left() - 6.];
            rows::line(cx, &mut name[0], &line.name, room, row.center().y, ink);
        }
        if let Held::Area(a, b, _) = &self.held {
            let area = Rect::new(a.x.min(b.x), a.y.min(b.y), a.x.max(b.x), a.y.max(b.y));
            cx.list().fill_rect(area, look::SELECTED.fade(0.18));
        }
        cx.list().pop_clip();
        let edge = Rect::new(scale.left(), r.y(), scale.left() + 1., r.max.y);
        cx.list().fill_rect(edge, look::CANVAS);
        let x = scale.x(self.sheet.time.get());
        if x >= scale.left() {
            let line = Rect::new(x - 0.75, r.y() + 6., x + 0.75, r.max.y);
            cx.list().fill_rect(line, look::SELECTED);
            let knob = Rect::from_xywh(x - 4.5, r.y() + RULER - 9., 9., 9.);
            cx.list().fill_rounded_rect(knob, 4.5, look::SELECTED);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        let scale = untrack(|| self.scale(r));
        match event {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => {
                cx.request_focus();
                untrack(|| self.press(cx, scale, *position, *clicks));
                cx.request_paint();
            }
            Event::PointerMove { position } => {
                return untrack(|| self.pull(cx, scale, *position));
            }
            Event::PointerUp { .. } => untrack(|| self.release(cx, scale)),
            Event::WindowFocusLost => {
                untrack(|| self.release(cx, scale));
                return Propagation::Continue;
            }
            Event::Scroll { position, delta } => {
                let held = cx.modifiers();
                untrack(|| {
                    if position.y < r.y() + RULER || held.command() || held.ctrl {
                        self.zoom(scale, position.x, delta.zoom_steps());
                    } else {
                        let by = match *delta {
                            astra::ScrollDelta::Lines { x, y } => [x * HIGH, y * HIGH],
                            astra::ScrollDelta::Pixels { x, y } => [x, y],
                        };
                        self.scroll(r, if held.shift { [by[1], by[0]] } else { by });
                    }
                });
            }
            Event::Key(k) if k.pressed => {
                let is =
                    |key: &str| matches!(&k.key, Key::Character(c) if c.eq_ignore_ascii_case(key));
                let command = k.modifiers.command();
                let act = if k.key.is(NamedKey::Delete) || k.key.is(NamedKey::Backspace) {
                    Act::Remove
                } else if command && is("c") {
                    Act::Copy
                } else if command && is("v") {
                    Act::Paste
                } else if !command && (is(" ") || k.key.is(NamedKey::Space)) {
                    Act::Play
                } else {
                    return Propagation::Continue;
                };
                (self.act)(act);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some(self.name.into())
    }
    fn access_items(&self, r: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        untrack(|| {
            let scale = self.scale(r);
            let mut all = Vec::new();
            let mut add = |label: String, rect: Rect| {
                all.push(AccessItem {
                    role: Role::ListItem,
                    label,
                    rect: rect.intersect(r),
                    state: AccessState::default(),
                    ..Default::default()
                });
            };
            for (i, line) in (self.lines)().into_iter().enumerate() {
                let row = scale.row(i);
                let name = Rect::new(row.x(), row.y(), scale.left(), row.max.y);
                add(line.name.clone(), name);
                for item in &line.items {
                    let place = if item.long > 0. {
                        scale.block(i, item)
                    } else {
                        let x = scale.x(item.at);
                        Rect::new(x - NEAR, row.y(), x + NEAR, row.max.y)
                    };
                    let what = if item.name.is_empty() {
                        &line.name
                    } else {
                        &item.name
                    };
                    add(format!("{what} at {:.2}", item.at), place);
                }
            }
            all
        })
    }
}
