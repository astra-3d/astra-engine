//! What is selected: its name, its place and its parts, with everything that can be set.

use crate::document::Document;
use crate::look::{self, IconText, Pictured};
use crate::parts::{button, changing, choice, dashes};
use astra::layout::{Align, Extent, SizeHint};
use astra::reactive::{Signal, effect, signal, untrack};
use astra::render::Border;
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::{
    Button, ColorPopup, Dropdown, Dynamic, Flex, Label, MenuEntry, NumberField, ScrollArea,
    TextCache, TextField, Toggle, Tooltip,
};
use astra::{Color, CursorIcon, Insets, NamedKey, Point, PointerButton, Rect};
use astra_engine_client::scene::{Holds, Object, ObjectId, Part, PartKind, Place, Property, Value};
use std::collections::BTreeSet;

/// Height of a row.
const ROW: f32 = 32.;
/// Where names begin.
const NAME: f32 = 16.;
/// What is free at the right for the way back.
const RIGHT: f32 = 38.;
const SIDE: f32 = 14.;
/// How far a place can be from the middle of the world, and how large something can be.
const FAR: f64 = 1e7;

fn field_at(width: f32) -> f32 {
    (width * 0.34).clamp(96., 180.)
}
/// The row in which a field is, without its name and what stands at its right.
fn field(r: Rect) -> Rect {
    let left = r.x() + field_at(r.width());
    Rect::new(left, r.y() + 3., (r.max.x - RIGHT).max(left), r.max.y - 3.)
}

/// What the panel has to be made again for. Values are followed by the fields themselves.
type Shape = Option<(Vec<astra_engine_client::scene::ObjectId>, Vec<Section>)>;
#[derive(Clone, Debug, PartialEq)]
struct Section {
    kind: String,
    /// Which settings are of use now.
    used: Vec<bool>,
    is_closed: bool,
}

pub fn inspector(document: Document) -> Element {
    let closed = signal(BTreeSet::<String>::new());
    let shape = move || -> Shape {
        let ids = document.selection.get();
        let object = document.object(*ids.last()?)?;
        let kinds = document.kinds();
        let section = |part: &Part| {
            let kind = kinds.get(&part.kind);
            let used = kind.map(|k| {
                let settings = k.read(part);
                let all = k.properties.iter();
                all.map(|p| settings.is_used(p)).collect()
            });
            Section {
                kind: part.kind.clone(),
                used: used.unwrap_or_default(),
                is_closed: closed.with(|c| c.contains(&part.kind)),
            }
        };
        let sections = object.parts.iter().map(section).collect();
        Some((ids, sections))
    };
    let sheet = Dynamic::new(shape, move |shape| {
        let object = untrack(|| document.active().and_then(|id| document.object(id)));
        match (shape, object) {
            (Some((ids, sections)), Some(object)) => {
                sheet(document, &object, ids.len(), sections, closed)
            }
            _ => column(vec![
                note("Nothing is selected."),
                note("Click an object to set it up here."),
            ]),
        }
    });
    ScrollArea::new().auto_hide().with(sheet)
}
fn column(rows: Vec<Element>) -> Element {
    Flex::column()
        .padding(Insets::symmetric(0., 8.))
        .cross_align(Align::Fill)
        .with(rows)
}
fn note(text: &str) -> Element {
    Flex::row()
        .padding(Insets::symmetric(SIDE, 8.))
        .with([Label::new(text).into()])
}

/// A signal for a field that goes both ways: it follows the scene, and changes it.
fn follow<T: Clone + PartialEq + 'static>(
    document: Document,
    read: impl Fn(&Object) -> Option<T> + 'static,
    write: impl Fn(T) + 'static,
) -> Option<Signal<T>> {
    let id = untrack(|| document.active())?;
    let now = move || document.object(id).as_ref().and_then(&read);
    let value = signal(untrack(&now)?);
    let now = std::rc::Rc::new(now);
    let seen = std::rc::Rc::clone(&now);
    effect(move || {
        if let Some(now) = seen() {
            untrack(|| value.set_if_changed(now));
        }
    });
    effect(move || {
        let new = value.get();
        untrack(|| {
            if now().is_some_and(|now| now != new) {
                write(new);
            }
        });
    });
    Some(value)
}

fn sheet(
    document: Document,
    object: &Object,
    many: usize,
    sections: &[Section],
    closed: Signal<BTreeSet<String>>,
) -> Element {
    let mut rows = vec![head(document, object, many)];
    if let Some(path) = &object.pattern {
        rows.push(link(document, path));
    }
    rows.push(divider("Transform"));
    rows.extend(places(document));
    let kinds = document.kinds();
    for section in sections {
        let kind = kinds.get(&section.kind).cloned();
        rows.push(band(document, section, kind.as_ref(), closed));
        if section.is_closed {
            continue;
        }
        let Some(kind) = kind else {
            let is_script = section.kind.starts_with(char::is_uppercase);
            rows.push(note(if is_script && document.builder().is_some() {
                "It can be set up here once its script is compiled."
            } else {
                "The project has no such part. It is kept as it is."
            }));
            continue;
        };
        if kind.properties.is_empty() {
            rows.push(note(kind.about));
        }
        for (property, _) in kind
            .properties
            .iter()
            .zip(&section.used)
            .filter(|(_, u)| **u)
        {
            rows.extend(property_row(document, kind.key, property));
        }
    }
    let add = Button::with_context("Add a part", move |cx| add_part(cx, document)).flat();
    let add = Flex::row()
        .main_align(Align::Center)
        .padding(Insets::symmetric(SIDE, 14.))
        .with([add.into()]);
    rows.push(add);
    column(rows)
}

/// Where a linked object comes from.
fn link(document: Document, path: &str) -> Element {
    let name = path.rsplit('/').next().unwrap_or_default();
    let name = name.rsplit_once('.').map_or(name, |(name, _)| name);
    let path = path.to_owned();
    let open = Button::with_context("Open", move |cx| {
        crate::bars::open_link(cx, document, &path);
    });
    let row = Flex::row()
        .spacing(8.)
        .cross_align(Align::Center)
        .padding(Insets::symmetric(SIDE, 4.))
        .with([
            open.flat().into(),
            Label::new(format!("From the file {name}")).into(),
        ]);
    Tooltip::new(
        "Changes in the file reach all that come from it. What is set here is only its own.",
    )
    .with(row)
}

/// The icon, whether it is on, and the name.
fn head(document: Document, object: &Object, many: usize) -> Element {
    let icon = object.parts.first().map(|p| look::part(&p.kind));
    let head = Head {
        icon: icon.unwrap_or((look::OBJECT, look::LABEL)),
        text: IconText::default(),
    };
    let on = follow(
        document,
        |o| Some(!o.off),
        move |on| {
            let ids = document.selected();
            document.change(|s| {
                for id in ids {
                    if let Some(object) = s.get_mut(id) {
                        object.off = !on;
                    }
                }
            });
        },
    );
    let on = on.map(|on| {
        Tooltip::new("Whether it is in the world").with(Toggle::new(on).named("In the world"))
    });
    let name: Element = if many > 1 {
        Label::new(format!("{many} objects, set together")).into()
    } else {
        let id = object.id;
        let write = move |name: String| {
            document.adjust(&format!("name {}", id.0), |s| {
                if let Some(object) = s.get_mut(id) {
                    object.name = name;
                }
            });
        };
        let name = follow(document, |o| Some(o.name.clone()), write);
        let name = name.unwrap_or_else(|| signal(String::new()));
        TextField::new(name).named("Name of the object").into()
    };
    Element::new(head).child(name).children(on)
}
struct Head {
    icon: (look::Icon, Color),
    text: IconText,
}
impl Widget for Head {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW + 8.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let mut right = r.max.x - SIDE;
        if cx.child_count() > 1 {
            let size = cx.child_hints()[1].preferred();
            let y = r.y() + 17. - size.height / 2.;
            let at = Rect::from_xywh(right - size.width, y, size.width, size.height);
            cx.place_child(1, at);
            right -= size.width + 10.;
        }
        let name = Rect::new(r.x() + 46., r.y() + 3., right.max(r.x() + 46.), r.y() + 31.);
        cx.place_child(0, name);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let (icon, color) = self.icon;
        let at = Point::new(r.x() + SIDE + 11., r.y() + 17.);
        self.text.paint(cx, icon, at, 22., color);
    }
}

fn divider(name: &'static str) -> Element {
    Element::new(Band {
        kind: String::new(),
        name: name.into(),
        about: "Where it is, relative to what it is in",
        icon: (look::MOVE, look::LABEL),
        document: None,
        closed: None,
        text: TextCache::default(),
        icons: Default::default(),
    })
}
/// The heading of a part.
fn band(
    document: Document,
    section: &Section,
    kind: Option<&PartKind>,
    closed: Signal<BTreeSet<String>>,
) -> Element {
    let key = section.kind.clone();
    let is_off = {
        let key = key.clone();
        move || {
            let object = document.active().and_then(|id| document.object(id));
            object.is_some_and(|o| o.part(&key).is_some_and(|p| p.off))
        }
    };
    let icon = move || {
        let icon = if is_off() { look::EYE_OFF } else { look::EYE };
        (icon, false)
    };
    let switched = key.clone();
    let switch = changing(icon, "Turn this part on or off", move |_| {
        let object = untrack(|| document.active().and_then(|id| document.object(id)));
        let off = object.is_some_and(|o| o.part(&switched).is_some_and(|p| !p.off));
        document.settle();
        document.set_part("off", &switched, |p| p.off = off);
        document.settle();
    });
    let source = kind.and_then(|k| k.source);
    let more = {
        let key = key.clone();
        button(look::MORE, "More", move |cx| {
            let (first, second) = (key.clone(), key.clone());
            let mut entries = vec![
                MenuEntry::item("Back to the defaults", None, move |_| {
                    document.settle();
                    document.set_part("all", &first, |p| p.settings.clear());
                    document.settle();
                })
                .icon(look::RESET),
                MenuEntry::separator(),
                MenuEntry::item("Remove", None, move |_| {
                    let ids = document.selected();
                    document.change(|s| {
                        for id in ids {
                            if let Some(object) = s.get_mut(id) {
                                object.parts.retain(|p| p.kind != second);
                            }
                        }
                    });
                    let active = untrack(|| document.active().and_then(|id| document.object(id)));
                    if active.is_some_and(|o| o.part(&second).is_some()) {
                        document.tell("It comes from the file of the object. Turn it off instead.");
                    }
                })
                .icon(look::BIN),
            ];
            if let Some(source) = source {
                let open = move |_: &mut EventCx<'_>| {
                    let folder = document.files.get_untracked().folder.clone();
                    let place = document.builder().map(|b| b.source().folder);
                    let place = place.map_or(folder, Into::into);
                    match crate::code::find(&place, source) {
                        Some(file) => document.open_code(&file, 1),
                        None => document.tell("The script is not in the project."),
                    }
                };
                let open =
                    MenuEntry::item("Open the script", None, open).icon_in(look::part("Script"));
                entries.splice(0..0, [open, MenuEntry::separator()]);
            }
            Dropdown::new(entries).open(cx);
        })
    };
    let band = Band {
        icon: look::part(&key),
        name: kind.map_or_else(|| key.clone(), |k| k.name.into()),
        about: kind.map_or("The project has no such part", |k| k.about),
        kind: key,
        document: Some(document),
        closed: Some(closed),
        text: TextCache::default(),
        icons: Default::default(),
    };
    let about = band.about;
    Tooltip::new(about).with(Element::new(band).children([switch, more]))
}
struct Band {
    kind: String,
    name: String,
    about: &'static str,
    icon: (look::Icon, Color),
    document: Option<Document>,
    /// None for a heading that is always open.
    closed: Option<Signal<BTreeSet<String>>>,
    text: TextCache,
    icons: [IconText; 2],
}
impl Band {
    fn toggle(&self) {
        if let Some(closed) = self.closed {
            closed.update(|c| {
                if !c.remove(&self.kind) {
                    c.insert(self.kind.clone());
                }
            });
        }
    }
}
impl Widget for Band {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(42.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        for i in 0..cx.child_count() {
            let x = r.max.x - 8. - 27. * (cx.child_count() - i) as f32;
            cx.place_child(i, Rect::from_xywh(x, r.y() + 8., 26., 26.));
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let bar = Rect::new(r.x(), r.y() + 6., r.max.x, r.max.y - 6.);
        cx.list().fill_rect(bar, look::CARD);
        let y = bar.center().y;
        let is_off = self.document.is_some_and(|d| {
            let object = d.active().and_then(|id| d.object(id));
            object.is_some_and(|o| o.part(&self.kind).is_some_and(|p| p.off))
        });
        let [caret, icon] = &mut self.icons;
        let is_closed = self.closed.map(|c| c.with(|c| c.contains(&self.kind)));
        if let Some(is_closed) = is_closed {
            let glyph = if is_closed { look::RIGHT } else { look::DOWN };
            caret.paint(cx, glyph, Point::new(r.x() + 13., y), 11., look::LABEL);
        }
        let (glyph, color) = self.icon;
        let color = if is_off { look::WIRE } else { color };
        icon.paint(cx, glyph, Point::new(r.x() + 32., y), 17., color);
        let ink = if is_off { look::LABEL } else { look::TITLE };
        let room = [r.x() + 48., r.max.x - 66.];
        crate::rows::line(cx, &mut self.text, &self.name, room, y, ink);
        if cx.shows_focus() {
            let ring = Border::new(1.5, look::SELECTED);
            cx.list().stroke_rounded_rect(bar, 3., ring);
        }
    }
    fn event(&mut self, _: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => self.toggle(),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => self.toggle(),
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        self.closed.is_some()
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.name.clone())
    }
}

fn add_part(cx: &mut EventCx<'_>, document: Document) {
    let object = untrack(|| document.active().and_then(|id| document.object(id)));
    let Some(object) = object else { return };
    let kinds = document.kinds();
    let missing = kinds.iter().filter(|k| object.part(k.key).is_none());
    let mut entries: Vec<_> = missing
        .map(|kind| {
            let key = kind.key;
            let add = move |_: &mut EventCx<'_>| {
                let ids = document.selected();
                document.change(|s| {
                    for id in ids {
                        if s.get(id).is_some_and(|o| o.part(key).is_none()) {
                            document.give(s, id, Part::new(key));
                        }
                    }
                });
            };
            MenuEntry::item(kind.name, None, add)
                .detail(kind.about)
                .icon_in(look::part(key))
        })
        .collect();
    if document.builder().is_some() {
        let new = move |cx: &mut EventCx<'_>| {
            crate::project::new_script(cx, document, true);
        };
        let new = MenuEntry::item("New script…", None, new);
        let new = new.detail("Write what it does in Rust.");
        entries.push(new.icon_in(look::part("Script")));
    }
    if entries.is_empty() {
        document.tell("It has every part that the project knows.");
        return;
    }
    let menu = Dropdown::new(entries).width(320.).centered();
    menu.searchable("Search parts", "There is no such part.")
        .open(cx);
}

/// Every colour that something in the scene has, each of them once.
fn colors(document: Document) -> Vec<Color> {
    let (scene, kinds) = (document.now(), document.kinds());
    let mut found: Vec<Color> = vec![];
    for part in scene.objects().iter().flat_map(|o| &o.parts) {
        let Some(kind) = kinds.get(&part.kind) else {
            continue;
        };
        for property in kind.properties {
            let is_color = matches!(property.holds, Holds::Color(_));
            if let Some(Value::Vector([r, g, b])) = part.settings.get(property.key)
                && is_color
            {
                let color = Color::rgba(*r, *g, *b, 1.);
                if !found.iter().any(|f| f.to_rgba8() == color.to_rgba8()) {
                    found.push(color);
                }
            }
        }
    }
    found
}

/// Changing a number by dragging its name.
struct Scrub {
    value: Signal<f64>,
    range: [f64; 2],
    /// How much one pixel changes at least.
    unit: f64,
}
impl Scrub {
    /// A hundredth of what it was for every pixel, so that small and large numbers go equally
    /// well, rounded to three digits.
    fn at(&self, start: f64, pixels: f64) -> f64 {
        let unit = (start.abs() * 0.01).max(self.unit);
        let digit = 10_f64.powf(unit.log10().floor());
        let value = ((start + pixels * unit) / digit).round() * digit;
        value.clamp(self.range[0], self.range[1])
    }
}
/// A number that is dragged: which, where the pointer was last, how far it went, and the
/// number at the beginning.
type Held = Option<(usize, f32, f64, f64)>;
/// What rows with numbers do with the pointer over their names.
fn scrub(
    cx: &mut EventCx<'_>,
    event: &Event,
    document: Document,
    held: &mut Held,
    scrubs: &[Scrub],
    at: impl Fn(Point) -> Option<usize>,
) -> Propagation {
    match event {
        Event::PointerDown {
            button: PointerButton::Primary,
            position,
            ..
        } => {
            let Some(i) = at(*position).filter(|i| *i < scrubs.len()) else {
                return Propagation::Continue;
            };
            *held = Some((i, position.x, 0., scrubs[i].value.get_untracked()));
            document.settle();
        }
        Event::PointerMove { position } => {
            if let Some((i, last, way, start)) = held {
                let keys = cx.modifiers();
                let speed = match (keys.shift, keys.alt) {
                    (true, _) => 10.,
                    (_, true) => 0.1,
                    _ => 1.,
                };
                *way += f64::from(position.x - *last) * speed;
                *last = position.x;
                scrubs[*i].value.set_if_changed(scrubs[*i].at(*start, *way));
            } else if at(*position).is_none_or(|i| i >= scrubs.len()) {
                return Propagation::Continue;
            }
            cx.set_cursor(CursorIcon::ResizeHorizontal);
        }
        Event::PointerUp { .. } | Event::WindowFocusLost if held.is_some() => {
            *held = None;
            document.settle();
        }
        _ => return Propagation::Continue,
    }
    cx.request_paint();
    Propagation::Stop
}

/// The name of a row, and the dots that lead to its field.
fn name(cx: &mut PaintCx<'_>, cache: &mut TextCache, name: &str, ink: Color, dots: bool) {
    let r = cx.rect();
    let end = r.x() + field_at(r.width()) - 8.;
    let room = [r.x() + NAME, end];
    let from = crate::rows::line(cx, cache, name, room, r.center().y, ink);
    let y = r.center().y + 5.;
    if dots && from + 4. < end {
        let (from, to) = (Point::new(from + 4., y), Point::new(end, y));
        dashes(cx.list(), from, to, [1., 3.], look::WIRE);
    }
}

type Get = fn(&Place) -> [f32; 3];
type Set = fn(&mut Place) -> &mut [f32; 3];
/// Position, rotation and scale.
fn places(document: Document) -> Vec<Element> {
    let rows: [(&str, Get, Set); 3] = [
        ("Position", |p| p.position, |p| &mut p.position),
        ("Rotation", |p| p.rotation, |p| &mut p.rotation),
        ("Scale", |p| p.scale, |p| &mut p.scale),
    ];
    let row = |(label, get, set): (&'static str, Get, Set)| {
        let default = get(&Place::default());
        let scrubs: Vec<Scrub> = (0..3)
            .filter_map(|i| {
                let value = follow(
                    document,
                    move |o| Some(f64::from(get(&o.place)[i])),
                    move |v: f64| {
                        document.set_place(&format!("{label} {i}"), |p| set(p)[i] = v as f32);
                    },
                )?;
                Some(Scrub {
                    value,
                    range: [-FAR, FAR],
                    unit: if label == "Rotation" { 0.5 } else { 0.01 },
                })
            })
            .collect();
        let reset = move || document.set_place(label, |p| *set(p) = default);
        axes(document, label, scrubs, default, reset)
    };
    rows.map(row).into()
}
fn axes(
    document: Document,
    label: &'static str,
    scrubs: Vec<Scrub>,
    default: [f32; 3],
    back: impl Fn() + 'static,
) -> Element {
    let names = ["X", "Y", "Z"];
    let fields = scrubs.iter().zip(names).map(|(scrub, axis)| {
        let field = NumberField::new(format!("{label} {axis}"), scrub.value, -FAR..=FAR);
        let field = field.precision(2).unlabelled();
        Element::new(field)
    });
    let fields: Vec<_> = fields.collect();
    let reset = button(look::RESET, "Back to the default", move |_| {
        document.settle();
        back();
        document.settle();
    });
    let row = Axes {
        document,
        label,
        scrubs,
        default,
        held: None,
        texts: Default::default(),
    };
    Element::new(row).children(fields).child(reset)
}
/// Three numbers in a row, with the letters of their axes.
struct Axes {
    document: Document,
    label: &'static str,
    scrubs: Vec<Scrub>,
    default: [f32; 3],
    held: Held,
    texts: [TextCache; 4],
}
impl Axes {
    const LETTER: f32 = 15.;
    fn cells(r: Rect) -> [Rect; 3] {
        let mut f = field(r);
        // Three numbers need more room than one.
        f.min.x = r.x() + (r.width() * 0.24).clamp(74., 130.);
        let wide = f.width() / 3.;
        [0., 1., 2.].map(|i| Rect::from_xywh(f.x() + i * wide, f.y(), wide - 5., f.height()))
    }
    fn letter(r: Rect, p: Point) -> Option<usize> {
        let near = |c: &Rect| Rect::from_xywh(c.x() - 2., c.y(), Self::LETTER, c.height());
        Self::cells(r).iter().position(|c| near(c).contains(p))
    }
    fn is_changed(&self) -> bool {
        let values = self.scrubs.iter().zip(self.default);
        values
            .into_iter()
            .any(|(s, d)| s.value.get() != f64::from(d))
    }
}
impl Widget for Axes {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let count = cx.child_count() - 1;
        for (i, cell) in Self::cells(r).into_iter().enumerate().take(count) {
            let left = (cell.x() + Self::LETTER).min(cell.max.x);
            cx.place_child(i, Rect::new(left, cell.y(), cell.max.x, cell.max.y));
        }
        let reset = Rect::from_xywh(r.max.x - RIGHT + 4., r.y() + 3., 26., 26.);
        let reset = if self.is_changed() { reset } else { Rect::ZERO };
        cx.place_child(count, reset);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let [label, letters @ ..] = &mut self.texts;
        name(cx, label, self.label, look::LABEL, false);
        let held = self.held.map(|h| h.0);
        for (i, cell) in Self::cells(r).into_iter().enumerate() {
            let ink = if held == Some(i) {
                Color::WHITE
            } else {
                look::AXES[i]
            };
            let text = letters[i].get(cx.fonts(), ["X", "Y", "Z"][i], &look::text(0.92));
            let y = (cell.center().y - text.size().height / 2.).round();
            cx.list().text(Point::new(cell.x() + 1., y), &text, ink);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        let at = |p| Self::letter(r, p);
        scrub(cx, event, self.document, &mut self.held, &self.scrubs, at)
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.label.into())
    }
}

/// Places after the point that suit a setting.
fn decimals(default: f32) -> usize {
    match default.abs() {
        d if d >= 100. => 0,
        d if d > 0. && d < 0.1 => 3,
        _ => 2,
    }
}
fn spaced(unit: &'static str) -> &'static str {
    match unit {
        "m" => " m",
        "s" => " s",
        "kg" => " kg",
        "m/s" => " m/s",
        "m/s²" => " m/s²",
        "N" => " N",
        "N/m" => " N/m",
        "/s" => " /s",
        other => other,
    }
}
/// The part of the object that a field is about.
fn value<T>(
    document: Document,
    kind: &'static str,
    object: &Object,
    read: impl Fn(&astra_engine_client::scene::Settings<'_>) -> T,
) -> Option<T> {
    let kinds = document.kinds();
    Some(read(&kinds.get(kind)?.read(object.part(kind)?)))
}

fn property_row(
    document: Document,
    kind: &'static str,
    property: &'static Property,
) -> Option<Element> {
    let key = property.key;
    let put = move |value: Value| {
        document.set_part(key, kind, |p| {
            p.settings.insert(key.into(), value.clone());
        });
    };
    let mut scrubs = vec![];
    let field: Element = match property.holds {
        Holds::Number {
            default,
            range,
            unit,
        } => {
            let number = follow(
                document,
                move |o| value(document, kind, o, |s| f64::from(s.number(key))),
                move |v: f64| put(Value::Number((v as f32).clamp(range.0, range.1))),
            )?;
            let (low, high) = (f64::from(range.0), f64::from(range.1));
            scrubs.push(Scrub {
                value: number,
                range: [low, high],
                unit: (f64::from(default.abs()) * 0.001).max((high - low).min(10.) * 0.001),
            });
            NumberField::new(property.label, number, low..=high)
                .precision(decimals(default))
                .unit(spaced(unit))
                .unlabelled()
                .into()
        }
        Holds::Choice(names) => {
            let index = follow(
                document,
                move |o| {
                    value(document, kind, o, |s| {
                        let now = s.choice(key);
                        names.iter().position(|n| *n == now).unwrap_or(0)
                    })
                },
                move |i: usize| {
                    if let Some(name) = names.get(i) {
                        document.settle();
                        put(Value::Text((*name).into()));
                        document.settle();
                    }
                },
            )?;
            choice(property.label, names, index)
        }
        Holds::Switch(_) => {
            let on = follow(
                document,
                move |o| value(document, kind, o, |s| s.switch(key)),
                move |on| {
                    document.settle();
                    put(Value::Switch(on));
                    document.settle();
                },
            )?;
            Flex::row()
                .cross_align(Align::Center)
                .with([Toggle::new(on).named(property.label).into()])
        }
        Holds::Whole { range, .. } => {
            let number = follow(
                document,
                move |o| value(document, kind, o, |s| f64::from(s.whole(key))),
                move |v: f64| {
                    let whole = (v.round() as i32).clamp(range.0, range.1);
                    put(Value::Number(whole as f32));
                },
            )?;
            let (low, high) = (f64::from(range.0), f64::from(range.1));
            scrubs.push(Scrub {
                value: number,
                range: [low, high],
                unit: 0.1,
            });
            NumberField::new(property.label, number, low..=high)
                .precision(0)
                .unlabelled()
                .into()
        }
        Holds::Vector(default) => {
            return Some(vector(document, kind, property, default));
        }
        Holds::Text(_) => {
            let text = follow(
                document,
                move |o| value(document, kind, o, |s| s.text(key).to_owned()),
                move |text| put(Value::Text(text)),
            )?;
            TextField::new(text).named(property.label).into()
        }
        Holds::Color(_) => {
            let color = move || {
                let object = document.active().and_then(|id| document.object(id));
                let color = object.and_then(|o| value(document, kind, &o, |s| s.color(key)));
                let [r, g, b] = color.unwrap_or_default();
                let mut color = Color::BLACK;
                (color.r, color.g, color.b) = (r, g, b);
                color
            };
            Element::new(Filled {
                name: property.label,
                text: Box::new(move || {
                    let c = color();
                    let [r, g, b] = [c.r, c.g, c.b].map(|v| (v * 255.).round() as u8);
                    format!("#{r:02X}{g:02X}{b:02X}")
                }),
                color: Some(Box::new(color)),
                act: Box::new(move |cx| {
                    let now = untrack(color);
                    document.settle();
                    ColorPopup::new(property.label, now)
                        .opaque()
                        .swatches("In this scene", colors(document))
                        .on_change(move |c| {
                            let new = [c.r, c.g, c.b].map(|v| v.clamp(0., 1.));
                            put(Value::Vector(new));
                        })
                        // Each pull at the colour is a step to undo.
                        .on_rest(move |_| document.settle())
                        .open(cx);
                }),
                cache: TextCache::default(),
                arrow: IconText::default(),
            })
        }
        Holds::Object => {
            let chosen = move || {
                let object = document.active().and_then(|id| document.object(id));
                object.and_then(|o| value(document, kind, &o, |s| s.object(key)))?
            };
            Element::new(Filled {
                name: property.label,
                text: Box::new(move || {
                    let object = chosen().and_then(|id| document.object(id));
                    object.map_or_else(|| "None".into(), |o| o.name)
                }),
                color: None,
                act: Box::new(move |cx| {
                    let menu = Dropdown::new(objects(document, untrack(chosen), put));
                    let menu = menu.width(cx.rect().width().max(240.));
                    menu.searchable("Search objects", "The scene has no such object.")
                        .open(cx);
                }),
                cache: TextCache::default(),
                arrow: IconText::default(),
            })
        }
        Holds::File(endings) => {
            let path = move || {
                let object = document.active().and_then(|id| document.object(id));
                let path =
                    object.and_then(|o| value(document, kind, &o, |s| s.text(key).to_owned()));
                path.unwrap_or_default()
            };
            Element::new(Filled {
                name: property.label,
                text: Box::new(move || {
                    let path = path();
                    match path.rsplit('/').next() {
                        Some("") | None => "None".into(),
                        Some(name) => name.into(),
                    }
                }),
                color: None,
                act: Box::new(move |cx| {
                    let now = untrack(path);
                    let files = document.files.get_untracked().with_endings(endings);
                    let files = [String::new()].into_iter().chain(files).map(|file| {
                        let title = file.rsplit('/').next().unwrap_or_default();
                        let title = if file.is_empty() { "None" } else { title };
                        let (is_now, folder) = (file == now, file.rsplit_once('/'));
                        let folder = folder.map(|(f, _)| f.to_owned()).unwrap_or_default();
                        let set = {
                            let file = file.clone();
                            move |_: &mut EventCx<'_>| {
                                document.settle();
                                put(Value::Text(file.clone()));
                                document.settle();
                            }
                        };
                        MenuEntry::item(title, None, set)
                            .selected(is_now)
                            .detail(folder)
                            .icon(if file.is_empty() {
                                look::NONE
                            } else {
                                look::MODEL
                            })
                    });
                    let menu = Dropdown::new(files.collect()).width(cx.rect().width().max(240.));
                    menu.searchable("Search files", "The project has no such file.")
                        .open(cx);
                }),
                cache: TextCache::default(),
                arrow: IconText::default(),
            })
        }
    };
    let reset = button(look::RESET, "Back to the default", move |_| {
        document.settle();
        document.set_part(key, kind, |p| {
            p.settings.remove(key);
        });
        document.settle();
    });
    let row = Row {
        document,
        kind,
        property,
        scrubs,
        held: None,
        name: TextCache::default(),
    };
    let row = Element::new(row).child(field).child(reset);
    Some(Tooltip::new(property.about).with(row))
}

/// All objects that a setting can point to, with what they are inside of.
fn objects(
    document: Document,
    now: Option<ObjectId>,
    put: impl Fn(Value) + Copy + 'static,
) -> Vec<MenuEntry> {
    let scene = document.now();
    let own = untrack(|| document.active());
    let others = scene.objects().iter().filter(|o| Some(o.id) != own);
    let others = others.map(|object| {
        let id = object.id;
        let above = object.parent.and_then(|p| scene.get(p));
        let set = move |_: &mut EventCx<'_>| {
            document.settle();
            put(Value::Object { object: id });
            document.settle();
        };
        MenuEntry::item(object.name.clone(), None, set)
            .selected(now == Some(id))
            .detail(above.map(|o| o.name.clone()).unwrap_or_default())
            .icon_in(crate::bars::icon_of(&object.parts))
    });
    others.collect()
}

/// A setting of three numbers.
fn vector(
    document: Document,
    kind: &'static str,
    property: &'static Property,
    default: [f32; 3],
) -> Element {
    let key = property.key;
    let read = move |o: &Object| value(document, kind, o, |s| s.vector(key));
    let scrub = |i: usize| {
        let write = move |v: f64| {
            let object = untrack(|| document.active().and_then(|id| document.object(id)));
            let before = object.as_ref().and_then(read).unwrap_or(default);
            document.set_part(&format!("{key} {i}"), kind, |p| {
                let mut all = match p.settings.get(key) {
                    Some(Value::Vector(all)) => *all,
                    _ => before,
                };
                all[i] = v as f32;
                p.settings.insert(key.into(), Value::Vector(all));
            });
        };
        Some(Scrub {
            value: follow(document, move |o| Some(f64::from(read(o)?[i])), write)?,
            range: [-FAR, FAR],
            unit: 0.01,
        })
    };
    let reset = move || {
        document.set_part(key, kind, |p| {
            p.settings.remove(key);
        });
    };
    let scrubs = (0..3).filter_map(scrub).collect();
    let row = axes(document, property.label, scrubs, default, reset);
    Tooltip::new(property.about).with(row)
}

/// The name of a setting, its field, and a button that brings the default back.
struct Row {
    document: Document,
    kind: &'static str,
    property: &'static Property,
    /// One for a number, and none for anything else.
    scrubs: Vec<Scrub>,
    held: Held,
    name: TextCache,
}
impl Row {
    fn is_changed(&self) -> bool {
        let object = self
            .document
            .active()
            .and_then(|id| self.document.object(id));
        let part = object.and_then(|o| o.part(self.kind).cloned());
        part.is_some_and(|p| p.settings.contains_key(self.property.key))
    }
}
impl Widget for Row {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, field(r));
        let reset = Rect::from_xywh(r.max.x - RIGHT + 4., r.y() + 3., 26., 26.);
        cx.place_child(1, if self.is_changed() { reset } else { Rect::ZERO });
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let ink = if self.held.is_some() || self.is_changed() {
            look::TITLE
        } else {
            look::LABEL
        };
        name(cx, &mut self.name, self.property.label, ink, true);
        // How far it is from its lowest to its highest value, where that says something.
        if let [Scrub { value, range, .. }] = &self.scrubs[..]
            && range[1] - range[0] <= 1.
        {
            let f = field(cx.rect());
            let share = ((value.get() - range[0]) / (range[1] - range[0])) as f32;
            let line = Rect::from_xywh(f.x(), f.max.y, f.width() * share, 2.);
            cx.list().fill_rect(line, look::SELECTED);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        let at = |p: Point| (p.x < r.x() + field_at(r.width())).then_some(0);
        scrub(cx, event, self.document, &mut self.held, &self.scrubs, at)
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.property.label.into())
    }
}

type Act = Box<dyn FnMut(&mut EventCx<'_>)>;
/// A field that shows a colour or the name of a file, and opens something to choose another.
struct Filled {
    name: &'static str,
    text: Box<dyn Fn() -> String>,
    color: Option<Box<dyn Fn() -> Color>>,
    act: Act,
    cache: TextCache,
    arrow: IconText,
}
impl Widget for Filled {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let wide = Extent::new(60., 140.).with_max(f32::INFINITY);
        SizeHint::new(wide, Extent::fixed(26.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let styles = cx.styles();
        let near = cx.is_hovered();
        let ground = if near {
            styles.palette.field_hover
        } else {
            styles.palette.field
        };
        let round = styles.theme.metrics.control_radius;
        cx.list().fill_rounded_rect(r, round, ground);
        let mut left = r.x() + 12.;
        if let Some(color) = &self.color {
            let swatch = Rect::from_xywh(r.x() + 5., r.y() + 5., 34., r.height() - 10.);
            cx.list().fill_rounded_rect(swatch, 3., color());
            let edge = Border::new(1., Color::WHITE.fade(0.12));
            cx.list().stroke_rounded_rect(swatch, 3., edge);
            left = swatch.max.x + 9.;
        } else {
            let ink = if near { look::TITLE } else { look::LABEL };
            let at = Point::new(r.max.x - 16., r.center().y);
            self.arrow.paint(cx, look::DOWN, at, 14., ink);
        }
        let room = [left, r.max.x - 26.];
        let text = (self.text)();
        crate::rows::line(cx, &mut self.cache, &text, room, r.center().y, look::TITLE);
        if cx.shows_focus() {
            let ring = Border::new(1.5, look::SELECTED);
            cx.list().stroke_rounded_rect(r, round, ring);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => (self.act)(cx),
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => (self.act)(cx),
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
    fn value(&self) -> Option<String> {
        Some(untrack(|| (self.text)()))
    }
}
