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
use astra_engine_client::scene::{
    Holds, Object, ObjectId, Part, PartKind, Place, Property, Settings, Value,
};
use std::collections::BTreeSet;
use std::rc::Rc;

/// Height of a row.
const ROW: f32 = 32.;
/// Where names begin.
const NAME: f32 = 16.;
/// What is free at the right for the way back.
const RIGHT: f32 = 38.;
const SIDE: f32 = 14.;
/// How much further in the insides of lists and groups are.
const DEEPER: f32 = 12.;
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
    /// How long its lists are.
    lengths: Vec<usize>,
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
            let mut lengths = vec![];
            for property in kind.into_iter().flat_map(|k| k.properties) {
                let value = kind.and_then(|k| k.read(part).value(property.key));
                count(value.as_ref(), &mut lengths);
            }
            Section {
                lengths,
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
/// The lengths of all lists in a value.
fn count(value: Option<&Value>, lengths: &mut Vec<usize>) {
    match value {
        Some(Value::List { list }) => {
            lengths.push(list.len());
            list.iter().for_each(|v| count(Some(v), lengths));
        }
        Some(Value::Group { group }) => group.values().for_each(|v| count(Some(v), lengths)),
        _ => {}
    }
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
            rows.extend(property_rows(document, Way::new(kind.key, property)));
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
        buttons: 0,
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
    let layout = document.layout;
    let mode = layout.mode_of(&key).map(|pane| {
        let sight = document.sight;
        let is_on = move || (layout.icon(pane), sight.mode.get() == Some(pane.name()));
        changing(is_on, pane.name(), move |_| {
            if untrack(|| sight.mode.get()) == Some(pane.name()) {
                sight.leave();
            } else {
                layout.show(pane);
            }
        })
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
        buttons: 2 + u8::from(mode.is_some()),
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
    Tooltip::new(about).with(Element::new(band).children(mode.into_iter().chain([switch, more])))
}
struct Band {
    /// How many buttons it has.
    buttons: u8,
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
        let room = [r.x() + 48., r.max.x - 12. - 27. * f32::from(self.buttons)];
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
fn name(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    name: &str,
    ink: Color,
    dots: bool,
    depth: usize,
) {
    let r = cx.rect();
    let end = r.x() + field_at(r.width()) - 8.;
    let room = [r.x() + NAME + depth as f32 * DEEPER, end];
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
        let reset = button(look::RESET, "Back to the default", move |_| {
            document.settle();
            document.set_place(label, |p| *set(p) = default);
            document.settle();
        });
        axes(document, label.into(), scrubs, Some(default), reset, 0)
    };
    rows.map(row).into()
}
fn axes(
    document: Document,
    label: String,
    scrubs: Vec<Scrub>,
    default: Option<[f32; 3]>,
    end: Element,
    depth: usize,
) -> Element {
    let names = ["X", "Y", "Z"];
    let fields = scrubs.iter().zip(names).map(|(scrub, axis)| {
        let field = NumberField::new(format!("{label} {axis}"), scrub.value, -FAR..=FAR);
        let field = field.precision(2).unlabelled();
        Element::new(field)
    });
    let fields: Vec<_> = fields.collect();
    let row = Axes {
        document,
        label,
        scrubs,
        default,
        depth,
        held: None,
        texts: Default::default(),
    };
    Element::new(row).children(fields).child(end)
}
/// Three numbers in a row, with the letters of their axes.
struct Axes {
    document: Document,
    label: String,
    scrubs: Vec<Scrub>,
    /// Without one, the button at the end is always there.
    default: Option<[f32; 3]>,
    depth: usize,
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
        let Some(default) = self.default else {
            return true;
        };
        let values = self.scrubs.iter().zip(default);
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
        name(cx, label, &self.label, look::LABEL, false, self.depth);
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
        Some(self.label.clone())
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
/// One step into a setting.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Item(usize),
    Field(&'static str),
}
/// Where a setting is, also inside of lists and groups.
#[derive(Clone, Copy)]
struct Way {
    kind: &'static str,
    /// The setting of the part, in which everything else is.
    key: &'static str,
    steps: [Option<Step>; Self::DEEPEST],
    /// What is there.
    property: &'static Property,
    /// What it is called: its own name, or that of the list that it is in.
    label: &'static str,
}
impl Way {
    const DEEPEST: usize = 6;
    fn new(kind: &'static str, property: &'static Property) -> Self {
        Self {
            kind,
            key: property.key,
            steps: [None; Self::DEEPEST],
            property,
            label: property.label,
        }
    }
    fn steps(&self) -> impl Iterator<Item = Step> + '_ {
        self.steps.iter().flatten().copied()
    }
    fn depth(&self) -> usize {
        self.steps().count()
    }
    fn item(&self) -> Option<usize> {
        match self.steps().last() {
            Some(Step::Item(i)) => Some(i),
            _ => None,
        }
    }
    /// Nothing if it is too deep for a panel.
    fn into(mut self, step: Step, property: &'static Property) -> Option<Self> {
        let depth = self.depth();
        *self.steps.get_mut(depth)? = Some(step);
        self.property = property;
        if !property.label.is_empty() {
            self.label = property.label;
        }
        Some(self)
    }
    /// The list that it is an item of.
    fn above(mut self) -> Self {
        if let Some(last) = self.depth().checked_sub(1) {
            self.steps[last] = None;
        }
        self
    }
    /// What people read in front of it. Items are counted from one.
    fn title(&self) -> String {
        self.item()
            .map_or_else(|| self.label.into(), |i| format!("{}", i + 1))
    }
    /// Asks the object for what is there.
    fn read<T>(
        &self,
        document: Document,
        object: &Object,
        read: impl Fn(&Settings<'_>, &str) -> T,
    ) -> Option<T> {
        let kinds = document.kinds();
        let mut settings = kinds.get(self.kind)?.read(object.part(self.kind)?);
        let mut key = self.key;
        for step in self.steps() {
            (settings, key) = match step {
                Step::Item(i) => (settings.list(key).nth(i)?, Settings::ITEM),
                Step::Field(field) => (settings.group(key), field),
            };
        }
        Some(read(&settings, key))
    }
    fn value(&self, document: Document) -> Option<Value> {
        let object = untrack(|| document.active().and_then(|id| document.object(id)))?;
        self.read(document, &object, |s, k| s.value(k))?
    }
    /// Sets it. Whatever it is in becomes a setting of its own as a whole.
    fn put(self, document: Document, value: Value) {
        let name = format!("{} {:?}", self.key, self.steps);
        let whole = if self.depth() == 0 {
            value
        } else {
            let top = Self {
                steps: [None; Self::DEEPEST],
                ..self
            };
            let Some(mut whole) = top.value(document) else {
                return;
            };
            let mut at = Some(&mut whole);
            for step in self.steps() {
                at = match (at, step) {
                    (Some(Value::List { list }), Step::Item(i)) => list.get_mut(i),
                    (Some(Value::Group { group }), Step::Field(key)) => {
                        // What was there before does not matter where it is missing.
                        Some(group.entry(key.into()).or_insert(Value::Switch(false)))
                    }
                    _ => None,
                };
            }
            let Some(at) = at else { return };
            *at = value;
            whole
        };
        document.set_part(&name, self.kind, |p| {
            p.settings.insert(self.key.into(), whole.clone());
        });
    }
    fn put_once(self, document: Document, value: Value) {
        document.settle();
        self.put(document, value);
        document.settle();
    }
    /// Brings the default back.
    fn reset(self, document: Document) {
        if self.depth() > 0 {
            return self.put(document, self.property.holds.default_value());
        }
        document.set_part(self.key, self.kind, |p| {
            p.settings.remove(self.key);
        });
    }
    fn change_list(self, document: Document, change: impl FnOnce(&mut Vec<Value>)) {
        if let Some(Value::List { mut list }) = self.value(document) {
            change(&mut list);
            self.put_once(document, Value::List { list });
        }
    }
    /// The button at the end of its row: what can be done with an item, or the way back.
    fn end(self, document: Document) -> Element {
        let Some(i) = self.item() else {
            return button(look::RESET, "Back to the default", move |_| {
                document.settle();
                self.reset(document);
                document.settle();
            });
        };
        let list = self.above();
        button(look::MORE, "More", move |cx| {
            let Some(Value::List { list: all }) = list.value(document) else {
                return;
            };
            let entry = |title: &str, icon, change: fn(&mut Vec<Value>, usize)| {
                let act = move |_: &mut EventCx<'_>| {
                    list.change_list(document, |all| {
                        if i < all.len() {
                            change(all, i);
                        }
                    });
                };
                MenuEntry::item(title, None, act).icon(icon)
            };
            let entries = vec![
                entry("Move up", look::TO_TOP, |all, i| {
                    all.swap(i, i.saturating_sub(1))
                })
                .disabled(i == 0),
                entry("Move down", look::TO_BOTTOM, |all, i| {
                    let last = all.len() - 1;
                    all.swap(i, (i + 1).min(last));
                })
                .disabled(i + 1 >= all.len()),
                entry("Duplicate", look::DUPLICATE, |all, i| {
                    all.insert(i, all[i].clone());
                }),
                MenuEntry::separator(),
                entry("Remove", look::BIN, |all, i| {
                    all.remove(i);
                }),
            ];
            Dropdown::new(entries).open(cx);
        })
    }
}

/// The row of a setting, and those of everything inside of it.
fn property_rows(document: Document, way: Way) -> Vec<Element> {
    let inside: Vec<Way> = match way.property.holds {
        Holds::List { of: [item], .. } => {
            let count = match way.value(document) {
                Some(Value::List { list }) => list.len(),
                _ => 0,
            };
            // More than anybody sets by hand would only make the panel slow.
            (0..count.min(MOST))
                .filter_map(|i| way.into(Step::Item(i), item))
                .collect()
        }
        Holds::Group(all) => (all.iter())
            .filter_map(|p| way.into(Step::Field(p.key), p))
            .collect(),
        _ => return property_row(document, way).into_iter().collect(),
    };
    let mut buttons = vec![];
    if let Holds::List { of: [item], .. } = way.property.holds {
        buttons.push(button(look::PLUS, "Add one", move |_| {
            way.change_list(document, |all| {
                // Mostly the next one is like the one before.
                let new = all.last().cloned();
                all.push(new.unwrap_or_else(|| item.holds.default_value()));
            });
        }));
    }
    buttons.push(way.end(document));
    let heading = Heading {
        document,
        way,
        text: TextCache::default(),
        note: TextCache::default(),
    };
    let heading = Element::new(heading).children(buttons);
    let heading = explained(way.property, heading);
    let inside = inside.into_iter().flat_map(|w| property_rows(document, w));
    [heading].into_iter().chain(inside).collect()
}
/// Items of a list that are shown.
const MOST: usize = 200;

/// The name of a list or a group, with its buttons.
struct Heading {
    document: Document,
    way: Way,
    text: TextCache,
    note: TextCache,
}
impl Widget for Heading {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let last = cx.child_count() - 1;
        let at = |i: usize| {
            let x = r.max.x - RIGHT + 4. - 28. * (last - i) as f32;
            Rect::from_xywh(x, r.y() + 3., 26., 26.)
        };
        let is_shown = is_changed(self.document, &self.way);
        for i in 0..last {
            cx.place_child(i, at(i));
        }
        cx.place_child(last, if is_shown { at(last) } else { Rect::ZERO });
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let is_changed = is_changed(self.document, &self.way);
        let ink = if is_changed { look::TITLE } else { look::LABEL };
        let title = self.way.title();
        name(cx, &mut self.text, &title, ink, false, self.way.depth());
        if let Some(Value::List { list }) = self.way.value(self.document) {
            let note = match list.len() {
                0 => "Empty".into(),
                count if count > MOST => format!("{count}, the first {MOST} are shown"),
                count => count.to_string(),
            };
            let room = [r.x() + field_at(r.width()) + 12., r.max.x - RIGHT - 28.];
            let y = r.center().y;
            crate::rows::line(cx, &mut self.note, &note, room, y, look::LABEL);
        }
    }
    fn role(&self) -> Role {
        Role::Group
    }
    fn label(&self) -> Option<String> {
        Some(self.way.title())
    }
}
/// Whether a setting is not the default. Items of a list are always their own.
fn is_changed(document: Document, way: &Way) -> bool {
    let object = document.active().and_then(|id| document.object(id));
    let Some(object) = object else { return false };
    if way.depth() == 0 {
        let part = object.part(way.kind);
        return part.is_some_and(|p| p.settings.contains_key(way.key));
    }
    let value = way.read(document, &object, |s, k| s.value(k)).flatten();
    way.item().is_some() || value.is_some_and(|v| v != way.property.holds.default_value())
}

fn property_row(document: Document, way: Way) -> Option<Element> {
    let property = way.property;
    let put = move |value: Value| way.put(document, value);
    let mut scrubs = vec![];
    let field: Element = match property.holds {
        Holds::Number {
            default,
            range,
            unit,
        } => {
            let number = follow(
                document,
                move |o| way.read(document, o, |s, k| f64::from(s.number(k))),
                move |v: f64| put(Value::Number((v as f32).clamp(range.0, range.1))),
            )?;
            let (low, high) = (f64::from(range.0), f64::from(range.1));
            scrubs.push(Scrub {
                value: number,
                range: [low, high],
                unit: (f64::from(default.abs()) * 0.001).max((high - low).min(10.) * 0.001),
            });
            NumberField::new(way.label, number, low..=high)
                .precision(decimals(default))
                .unit(spaced(unit))
                .unlabelled()
                .into()
        }
        Holds::Choice(names) => {
            let index = follow(
                document,
                move |o| {
                    way.read(document, o, |s, k| {
                        let now = s.choice(k);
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
            choice(way.label, names, index)
        }
        Holds::Switch(_) => {
            let on = follow(
                document,
                move |o| way.read(document, o, |s, k| s.switch(k)),
                move |on| {
                    document.settle();
                    put(Value::Switch(on));
                    document.settle();
                },
            )?;
            Flex::row()
                .cross_align(Align::Center)
                .with([Toggle::new(on).named(way.label).into()])
        }
        Holds::Whole { range, .. } => {
            let number = follow(
                document,
                move |o| way.read(document, o, |s, k| f64::from(s.whole(k))),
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
            NumberField::new(way.label, number, low..=high)
                .precision(0)
                .unlabelled()
                .into()
        }
        Holds::Vector(default) => {
            return Some(vector(document, way, default));
        }
        Holds::Text(_) => {
            let text = follow(
                document,
                move |o| way.read(document, o, |s, k| s.text(k).to_owned()),
                move |text| put(Value::Text(text)),
            )?;
            TextField::new(text).named(way.label).into()
        }
        Holds::Color(_) => {
            let color = move || {
                let object = document.active().and_then(|id| document.object(id));
                let color = object.and_then(|o| way.read(document, &o, |s, k| s.color(k)));
                let [r, g, b] = color.unwrap_or_default();
                let mut color = Color::BLACK;
                (color.r, color.g, color.b) = (r, g, b);
                color
            };
            let put = move |c: Color| {
                let new = [c.r, c.g, c.b].map(|v| v.clamp(0., 1.));
                put(Value::Vector(new));
            };
            let swatches = move || colors(document);
            // Each pull at the colour is a step to undo.
            color_field(way.label, color, put, swatches, move || document.settle())
        }
        Holds::Object => {
            let chosen = move || {
                let object = document.active().and_then(|id| document.object(id));
                object.and_then(|o| way.read(document, &o, |s, k| s.object(k)))?
            };
            Element::new(Filled {
                name: way.label.into(),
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
        Holds::List { .. } | Holds::Group(_) => return None,
        Holds::File(endings) => {
            let path = move || {
                let object = document.active().and_then(|id| document.object(id));
                let path = object.and_then(|o| way.read(document, &o, |s, k| s.text(k).to_owned()));
                path.unwrap_or_default()
            };
            Element::new(Filled {
                name: way.label.into(),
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
    let row = Row {
        document,
        way,
        scrubs,
        held: None,
        name: TextCache::default(),
    };
    let row = Element::new(row).child(field).child(way.end(document));
    Some(explained(property, row))
}
/// Says what a setting does, if anybody has written that.
fn explained(property: &'static Property, row: Element) -> Element {
    if property.about.is_empty() {
        row
    } else {
        Tooltip::new(property.about).with(row)
    }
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
fn vector(document: Document, way: Way, default: [f32; 3]) -> Element {
    let read = move |o: &Object| way.read(document, o, |s, k| s.vector(k));
    let scrub = |i: usize| {
        let write = move |v: f64| {
            let object = untrack(|| document.active().and_then(|id| document.object(id)));
            let before = object.as_ref().and_then(read).unwrap_or(default);
            if way.depth() > 0 {
                let mut all = before;
                all[i] = v as f32;
                return way.put(document, Value::Vector(all));
            }
            document.set_part(&format!("{} {i}", way.key), way.kind, |p| {
                let mut all = match p.settings.get(way.key) {
                    Some(Value::Vector(all)) => *all,
                    _ => before,
                };
                all[i] = v as f32;
                p.settings.insert(way.key.into(), Value::Vector(all));
            });
        };
        Some(Scrub {
            value: follow(document, move |o| Some(f64::from(read(o)?[i])), write)?,
            range: [-FAR, FAR],
            unit: 0.01,
        })
    };
    let scrubs = (0..3).filter_map(scrub).collect();
    let default = way.item().is_none().then_some(default);
    let end = way.end(document);
    let row = axes(document, way.title(), scrubs, default, end, way.depth());
    explained(way.property, row)
}

/// The name of a setting, its field, and a button that brings the default back.
struct Row {
    document: Document,
    way: Way,
    /// One for a number, and none for anything else.
    scrubs: Vec<Scrub>,
    held: Held,
    name: TextCache,
}
impl Widget for Row {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(ROW))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, field(r));
        let reset = Rect::from_xywh(r.max.x - RIGHT + 4., r.y() + 3., 26., 26.);
        let is_shown = is_changed(self.document, &self.way);
        cx.place_child(1, if is_shown { reset } else { Rect::ZERO });
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let ink = if self.held.is_some() || is_changed(self.document, &self.way) {
            look::TITLE
        } else {
            look::LABEL
        };
        let title = self.way.title();
        name(cx, &mut self.name, &title, ink, true, self.way.depth());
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
        Some(self.way.title())
    }
}

/// A field for a colour, which opens the colour popup. `swatches` are the colours that are offered
/// there, and `rest` is called before and after each pull at the colour.
pub fn color_field(
    name: impl Into<String>,
    color: impl Fn() -> Color + 'static,
    put: impl Fn(Color) + 'static,
    swatches: impl Fn() -> Vec<Color> + 'static,
    rest: impl Fn() + 'static,
) -> Element {
    let name = name.into();
    let title = name.clone();
    let color = Rc::new(color);
    let (put, rest) = (Rc::new(put), Rc::new(rest));
    let shown = Rc::clone(&color);
    let text = {
        let color = Rc::clone(&color);
        move || {
            let c = color();
            let [r, g, b] = [c.r, c.g, c.b].map(|v| (v * 255.).round() as u8);
            format!("#{r:02X}{g:02X}{b:02X}")
        }
    };
    Element::new(Filled {
        name,
        text: Box::new(text),
        color: Some(Box::new(move || shown())),
        act: Box::new(move |cx| {
            let now = untrack(|| color());
            rest();
            let (put, rest) = (Rc::clone(&put), Rc::clone(&rest));
            ColorPopup::new(title.clone(), now)
                .opaque()
                .swatches("In use", untrack(&swatches))
                .on_change(move |c| put(c))
                .on_rest(move |_| rest())
                .open(cx);
        }),
        cache: TextCache::default(),
        arrow: IconText::default(),
    })
}

type Act = Box<dyn FnMut(&mut EventCx<'_>)>;
/// A field that shows a colour or the name of a file, and opens something to choose another.
struct Filled {
    name: String,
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
        Some(self.name.clone())
    }
    fn value(&self) -> Option<String> {
        Some(untrack(|| (self.text)()))
    }
}
