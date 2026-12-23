//! Controls that several panels share.

use crate::look::{self, Icon, IconText};
use astra::layout::{Extent, SizeHint};
use astra::reactive::Signal;
use astra::render::{Border, DisplayList};
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::{Dropdown, MenuEntry, TextCache, TextField, Tooltip};
use astra::{Color, CursorIcon, FontWeight, NamedKey, Point, PointerButton, Rect};

/// What a button shows, in its rectangle and with an ink that fits its state.
type Draw = Box<dyn FnMut(&mut PaintCx<'_>, Rect, Color)>;
/// A small button that draws itself.
struct Press<F> {
    name: &'static str,
    size: [f32; 2],
    draw: Draw,
    act: F,
}
impl<F: FnMut(&mut EventCx<'_>) + 'static> Widget for Press<F> {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::fixed(self.size[0]), Extent::fixed(self.size[1]))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let ink = if cx.is_hovered() {
            look::TITLE
        } else {
            look::LABEL
        };
        if cx.is_pressed() {
            cx.list().fill_rounded_rect(r, 5., look::CANVAS);
        }
        (self.draw)(cx, r, ink);
        if cx.shows_focus() {
            let ring = Border::new(1.5, look::SELECTED);
            cx.list().stroke_rounded_rect(r, 5., ring);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => {}
            Event::PointerUp {
                button: PointerButton::Primary,
                position,
            } => {
                if cx.is_pressed() && cx.rect().contains(*position) {
                    (self.act)(cx);
                }
            }
            Event::Key(k)
                if k.pressed
                    && !k.repeat
                    && (k.key.is(NamedKey::Enter) || k.key.is(NamedKey::Space)) =>
            {
                (self.act)(cx);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Button
    }
    fn label(&self) -> Option<String> {
        Some(self.name.into())
    }
}

/// A button with an icon of the library.
pub fn button(
    icon: Icon,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element {
    changing(move || (icon, false), name, act)
}
/// A button with an icon that can change, and that shines while something is on.
pub fn changing(
    icon: impl Fn() -> (Icon, bool) + 'static,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element {
    let icon = move || {
        let (icon, on) = icon();
        (icon, on.then_some(look::SELECTED))
    };
    colored(icon, name, act)
}
/// A button with an icon that can change, sometimes in a colour of its own.
pub fn colored(
    icon: impl Fn() -> (Icon, Option<Color>) + 'static,
    name: &'static str,
    act: impl FnMut(&mut EventCx<'_>) + 'static,
) -> Element {
    let mut text = IconText::default();
    drawn(name, [26.; 2], act, move |cx, r, ink| {
        let (icon, color) = icon();
        text.paint(cx, icon, r.center(), 18., color.unwrap_or(ink));
    })
}
/// A button that draws itself.
pub fn drawn(
    name: &'static str,
    size: [f32; 2],
    act: impl FnMut(&mut EventCx<'_>) + 'static,
    draw: impl FnMut(&mut PaintCx<'_>, Rect, Color) + 'static,
) -> Element {
    Tooltip::new(name).with(Press {
        name,
        size,
        draw: Box::new(draw),
        act,
    })
}

/// A field to search in a panel. Like the icons beside it, it has no box of its own: a
/// magnifier, the text, and a cross to be rid of it.
pub fn search(text: Signal<String>, hint: &'static str, name: &'static str) -> Element {
    let weight = FontWeight::new(620.);
    let field = TextField::new(text)
        .frameless()
        .text_weight(weight)
        .placeholder(hint)
        .placeholder_weight(weight)
        .named(name);
    let clear = button(look::CROSS, "Clear the search", move |_| {
        text.set(String::new());
    });
    let icon = IconText::default();
    Element::new(Search { text, icon }).children([field.into(), clear])
}
struct Search {
    text: Signal<String>,
    icon: IconText,
}
impl Widget for Search {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(60., 160.), Extent::fixed(28.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let has_text = self.text.with(|t| !t.is_empty());
        let end = if has_text { r.max.x - 26. } else { r.max.x };
        cx.place_child(0, Rect::new(r.x() + 18., r.y(), end, r.max.y));
        let cross = Rect::from_xywh(end, r.center().y - 13., 26., 26.);
        cx.place_child(1, if has_text { cross } else { Rect::ZERO });
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let is_used = cx.is_hovered() || self.text.with(|t| !t.is_empty());
        let ink = if is_used { look::TITLE } else { look::LABEL };
        let at = Point::new(r.x() + 10., r.center().y);
        self.icon.paint(cx, look::SEARCH, at, 16., ink);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerMove { .. } => cx.set_cursor(CursorIcon::Text),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => {
                if self.text.get_untracked().is_empty() {
                    return Propagation::Continue;
                }
                self.text.set(String::new());
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

/// A line of dots or dashes, level or upright.
pub fn dashes(list: &mut DisplayList, from: Point, to: Point, [on, off]: [f32; 2], color: Color) {
    let level = (to.x - from.x).abs() > (to.y - from.y).abs();
    let long = if level { to.x - from.x } else { to.y - from.y };
    for i in 0..(long / (on + off)).max(0.) as u16 {
        let at = f32::from(i) * (on + off);
        let dash = if level {
            Rect::from_xywh((from.x + at).round(), from.y.round(), on, 1.)
        } else {
            Rect::from_xywh(from.x.round(), (from.y + at).round(), 1., on)
        };
        list.fill_rect(dash, color);
    }
}

/// One of several names, chosen from a menu. Flat like the other fields: only its ground,
/// without an edge or a shadow.
struct Choice {
    name: &'static str,
    names: Vec<String>,
    index: Signal<usize>,
    text: TextCache,
    arrow: IconText,
}
/// A field that shows one of several names and opens a menu with all of them.
pub fn choice(name: &'static str, names: &[&str], index: Signal<usize>) -> Element {
    Element::new(Choice {
        name,
        names: names.iter().map(|n| (*n).to_owned()).collect(),
        index,
        text: TextCache::default(),
        arrow: IconText::default(),
    })
}
impl Choice {
    const HIGH: f32 = 28.;
    fn open(&self, cx: &mut EventCx<'_>) {
        let now = self.index.get_untracked();
        let entries = self.names.iter().enumerate().map(|(i, name)| {
            let index = self.index;
            let choose = move |_: &mut EventCx<'_>| index.set_if_changed(i);
            MenuEntry::item(name.clone(), None, choose).selected(i == now)
        });
        Dropdown::new(entries.collect())
            .width(cx.rect().width().max(110.))
            .open(cx);
    }
    fn step(&self, by: isize) {
        let last = self.names.len().saturating_sub(1);
        let next = self.index.get_untracked().saturating_add_signed(by);
        self.index.set_if_changed(next.min(last));
    }
}
impl Widget for Choice {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        let style = look::text(1.);
        let widths = self.names.iter();
        let widths = widths.map(|n| self.text.get(cx.fonts(), n, &style).size().width);
        let wide = widths.fold(0., f32::max).ceil() + 44.;
        SizeHint::new(
            Extent::new(60., wide).with_max(f32::INFINITY),
            Extent::fixed(Self::HIGH),
        )
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let styles = cx.styles();
        let (ground, ink) = if cx.is_hovered() {
            (styles.palette.field_hover, look::TITLE)
        } else {
            (styles.palette.field, look::LABEL)
        };
        let round = styles.theme.metrics.control_radius;
        cx.list().fill_rounded_rect(r, round, ground);
        if cx.shows_focus() {
            let ring = Border::new(1.5, look::SELECTED);
            cx.list().stroke_rounded_rect(r, round, ring);
        }
        let now = self.names.get(self.index.get());
        let now = now.cloned().unwrap_or_default();
        let room = r.width() - 38.;
        let layout = (self.text).get_elided(cx.fonts(), &now, &look::text(1.), room);
        let top = r.y() + (r.height() - layout.size().height) / 2.;
        cx.list()
            .text(Point::new(r.x() + 12., top.round()), &layout, look::TITLE);
        let at = Point::new(r.max.x - 16., r.center().y);
        self.arrow.paint(cx, look::DOWN, at, 14., ink);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => self.open(cx),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => self.open(cx),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowDown) => self.step(1),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::ArrowUp) => self.step(-1),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::ComboBox
    }
    fn label(&self) -> Option<String> {
        Some(self.name.into())
    }
    fn value(&self) -> Option<String> {
        self.names.get(self.index.get_untracked()).cloned()
    }
}
