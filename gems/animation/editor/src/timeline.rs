//! A movement from its beginning to its end, with the moments that scripts hear, those that go on
//! for a while, and the values that the movement sets.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, signal, untrack};
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::{Dropdown, Dynamic, Flex, MenuEntry, TextCache};
use ae_editor::astra::{CursorIcon, NamedKey, Point, PointerButton, Rect};
use ae_editor::kit::{self, IconText, Pictured, icons};
use ae_gem_animation::{Course, Graph, Key, Moment};

use crate::fields::{head, number, text};
use crate::open::Open;

/// The room at both sides of the line.
const SIDE: f32 = 18.0;
/// The height of the numbers above the line.
const RULER: f32 = 22.0;
/// How near the pointer has to be to a moment.
const NEAR: f32 = 7.0;

/// The timeline with its heading.
pub fn timeline(open: Open) -> Element {
    let says = move || {
        let Some(motion) = open.on_timeline() else {
            return ("No movement".into(), kit::LABEL);
        };
        let motions = open.motions.get();
        let length = motions
            .as_ref()
            .and_then(|m| Some(m.all[m.find(&motion)?].length));
        let is_alone = open.motion.with(Option::is_some);
        let more = if is_alone {
            ""
        } else {
            ", as the graph shows it"
        };
        (
            format!("{motion}  {:.2} s{more}", length.unwrap_or(0.0)),
            kit::TITLE,
        )
    };
    let preview = open.preview.get_untracked();
    let (runs, other) = (preview.clone(), preview);
    let play = kit::changing(
        move || {
            let icon = if runs.runs() {
                icons::PAUSE
            } else {
                icons::PLAY
            };
            (icon, false)
        },
        "Play or pause the preview",
        move |_| {
            let runs = untrack(|| other.runs());
            other.run(!runs);
        },
    );
    let key: Signal<Option<[usize; 2]>> = signal(None);
    let add = kit::button(icons::PLUS, "Add to the movement here", move |cx| {
        let mut entries = vec![
            MenuEntry::item("Moment", None, move |_| add(open, None)).icon(icons::MARK),
            MenuEntry::item("Moment that goes on", None, move |_| add(open, Some(0.2)))
                .icon(icons::MARK),
        ];
        let values = untrack(|| open.graph.with(|g| g.values.clone()));
        for value in values {
            let title = format!("Curve of {}", value.name);
            let add = move |_: &mut EventCx<'_>| add_key(open, key, &value.name);
            entries.push(MenuEntry::item(title, None, add).icon(icons::GRAPH));
        }
        Dropdown::new(entries).open(cx);
    });
    let back = kit::changing(
        move || (icons::GRAPH, open.motion.with(Option::is_none)),
        "Show what the graph does",
        move |_| {
            open.motion.set(None);
            open.preview.get_untracked().run(true);
        },
    );
    let name = Dynamic::new(
        move || (open.moment.get(), key.get()),
        move |(moment, key)| {
            if let Some([course, key]) = *key {
                let field = number(
                    open,
                    "What the value is there".into(),
                    [-1000.0, 1000.0],
                    move |g| Some(g.curves.get(course)?.keys.get(key)?.to),
                    move |g, to| {
                        if let Some(key) = key_mut(g, [course, key]) {
                            key.to = to;
                        }
                    },
                );
                return field.unwrap_or_else(|| Flex::row().with([]));
            }
            let field = moment.and_then(|i| {
                text(
                    open,
                    "Name of the moment".into(),
                    move |g| Some(g.events.get(i)?.name.clone()),
                    move |g, name| {
                        if !name.trim().is_empty() {
                            g.events[i].name = name;
                        }
                    },
                )
            });
            field.unwrap_or_else(|| Flex::row().with([]))
        },
    );
    let track = Element::new(Track {
        open,
        key,
        held: Held::Nothing,
        numbers: Vec::new(),
        names: Vec::new(),
        values: Vec::new(),
        icon: IconText::default(),
    });
    Element::new(Parts).children([head(says, [back, play, add]), name.into(), track])
}

fn add(open: Open, lasts: Option<f32>) {
    let Some(motion) = untrack(|| open.on_timeline()) else {
        return;
    };
    let at = open.live.with(|l| l.motion.as_ref().map_or(0.0, |m| m.1));
    let mut new = 0;
    open.edit("", |g| {
        new = g.events.len();
        g.events.push(Moment {
            motion,
            at: rounded(at),
            until: lasts.map(|lasts| rounded(at + lasts)),
            name: if lasts.is_some() { "open" } else { "step" }.into(),
        });
    });
    open.moment.set(Some(new));
}

/// Adds a key to the curve of a value, or begins one.
fn add_key(open: Open, chosen: Signal<Option<[usize; 2]>>, value: &str) {
    let Some(motion) = untrack(|| open.on_timeline()) else {
        return;
    };
    let at = open.live.with(|l| l.motion.as_ref().map_or(0.0, |m| m.1));
    let mut new = None;
    open.edit("", |g| {
        let is_it = |c: &Course| c.motion == motion && c.value == value;
        let course = g.curves.iter().position(is_it).unwrap_or_else(|| {
            g.curves.push(Course {
                motion: motion.clone(),
                value: value.to_owned(),
                // It is the same everywhere in the beginning.
                keys: Vec::new(),
            });
            g.curves.len() - 1
        });
        let keys = &g.curves[course].keys;
        let to = ae_gem_animation::at(keys, at, None).unwrap_or(1.0);
        new = Some([course, put(g, course, at, to)]);
    });
    open.moment.set_if_changed(None);
    chosen.set(new);
}

/// Puts a key into a curve, in the order of time.
fn put(graph: &mut Graph, course: usize, at: f32, to: f32) -> usize {
    let (keys, at) = (&mut graph.curves[course].keys, rounded(at));
    let place = keys.partition_point(|k| k.at < at);
    let to = (to * 100.0).round() / 100.0;
    let how = Default::default();
    keys.insert(place, Key { at, to, how });
    place
}

fn key_mut(graph: &mut Graph, [course, key]: [usize; 2]) -> Option<&mut Key<f32>> {
    graph.curves.get_mut(course)?.keys.get_mut(key)
}

/// Files are easier to read with short numbers.
fn rounded(at: f32) -> f32 {
    (at.clamp(0.0, 1.0) * 1000.0).round() / 1000.0
}

/// The heading with the name of the moment in it, above the line.
struct Parts;
impl Widget for Parts {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ae_editor::astra::ui::ArrangeCx<'_>) {
        let r = cx.rect();
        let high = crate::fields::HIGH;
        cx.place_child(0, Rect::from_xywh(r.x(), r.y(), r.width(), high));
        // Beside the buttons at the end of the heading.
        let wide = 150.0_f32.min(r.width() * 0.35);
        let name = Rect::from_xywh(r.max.x - 98.0 - wide, r.y() + 3.0, wide, high - 6.0);
        cx.place_child(1, name);
        cx.place_child(2, Rect::new(r.x(), r.y() + high, r.max.x, r.max.y));
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Held {
    Nothing,
    Place,
    Moment(usize),
    /// The end of a moment that goes on.
    End(usize),
    Key([usize; 2]),
}

struct Track {
    open: Open,
    /// The curve and the key in it that is selected.
    key: Signal<Option<[usize; 2]>>,
    held: Held,
    numbers: Vec<TextCache>,
    names: Vec<TextCache>,
    values: Vec<TextCache>,
    icon: IconText,
}

impl Track {
    fn x(r: Rect, part: f32) -> f32 {
        r.x() + SIDE + (r.width() - 2.0 * SIDE).max(1.0) * part
    }
    fn part(r: Rect, x: f32) -> f32 {
        ((x - r.x() - SIDE) / (r.width() - 2.0 * SIDE).max(1.0)).clamp(0.0, 1.0)
    }
    /// The moments of the movement: which ones they are, where, and their names.
    fn moments(&self) -> Vec<(usize, f32, Option<f32>, String)> {
        let Some(motion) = self.open.on_timeline() else {
            return Vec::new();
        };
        self.open.graph.with(|g| {
            let all = g.events.iter().enumerate();
            all.filter(|(_, e)| e.motion == motion)
                .map(|(i, e)| (i, e.at, e.until, e.name.clone()))
                .collect()
        })
    }
    /// The curves of the movement: which ones they are, and the lowest and highest value.
    fn curves(&self) -> (Vec<(usize, Course)>, [f32; 2]) {
        let Some(motion) = self.open.on_timeline() else {
            return (Vec::new(), [0.0, 1.0]);
        };
        let all: Vec<(usize, Course)> = self.open.graph.with(|g| {
            let all = g.curves.iter().cloned().enumerate();
            all.filter(|(_, c)| c.motion == motion).collect()
        });
        let keys = all.iter().flat_map(|(_, c)| &c.keys);
        let ends = keys.fold([0.0_f32, 1.0_f32], |[a, b], k| [a.min(k.to), b.max(k.to)]);
        (all, ends)
    }
    /// Where the moments and the curves are. Without curves the moments have all of it.
    fn parts(r: Rect, has_curves: bool) -> [Rect; 2] {
        let top = r.y() + RULER;
        let high = (r.max.y - top).max(0.0);
        let middle = if has_curves {
            top + (high * 0.42).min(66.0)
        } else {
            r.max.y
        };
        [
            Rect::new(r.x(), top, r.max.x, middle),
            Rect::new(r.x(), middle, r.max.x, r.max.y),
        ]
    }
    fn y(below: Rect, [low, high]: [f32; 2], value: f32) -> f32 {
        let part = (value - low) / (high - low);
        below.max.y - 8.0 - (below.height() - 16.0).max(1.0) * part
    }
    fn value(below: Rect, [low, high]: [f32; 2], y: f32) -> f32 {
        let part = (below.max.y - 8.0 - y) / (below.height() - 16.0).max(1.0);
        low + (high - low) * part.clamp(0.0, 1.0)
    }
    /// What the pointer would take.
    fn under(&self, r: Rect, at: Point) -> Held {
        let (curves, ends) = untrack(|| self.curves());
        let [above, below] = Self::parts(r, !curves.is_empty());
        let x = |part: f32| Self::x(r, part);
        if above.contains(at) {
            let mut near = (NEAR, Held::Place);
            for (i, part, until, _) in untrack(|| self.moments()) {
                let far = (x(part) - at.x).abs();
                if far < near.0 {
                    near = (far, Held::Moment(i));
                }
                let far = until.map_or(NEAR, |until| (x(until) - at.x).abs());
                if far < near.0 {
                    near = (far, Held::End(i));
                }
            }
            return near.1;
        }
        if below.contains(at) {
            let mut near = (NEAR * 1.5, Held::Place);
            for (i, course) in &curves {
                for (k, key) in course.keys.iter().enumerate() {
                    let y = Self::y(below, ends, key.to);
                    let far = (x(key.at) - at.x).hypot(y - at.y);
                    if far < near.0 {
                        near = (far, Held::Key([*i, k]));
                    }
                }
            }
            return near.1;
        }
        Held::Place
    }
    /// A double click between the keys of the nearest curve makes one there.
    fn add_key_at(&self, r: Rect, at: Point) -> bool {
        let (curves, ends) = untrack(|| self.curves());
        let below = Self::parts(r, !curves.is_empty())[1];
        if curves.is_empty() || !below.contains(at) {
            return false;
        }
        let part = Self::part(r, at.x);
        let far = |course: &Course| {
            let now = ae_gem_animation::at(&course.keys, part, None).unwrap_or(0.0);
            (Self::y(below, ends, now) - at.y).abs()
        };
        let near = curves.iter().min_by(|a, b| far(&a.1).total_cmp(&far(&b.1)));
        if let Some(&(course, _)) = near {
            let to = Self::value(below, ends, at.y);
            let mut new = 0;
            self.open.edit("", |g| new = put(g, course, part, to));
            self.key.set(Some([course, new]));
        }
        true
    }
    fn paint_curves(&mut self, cx: &mut PaintCx<'_>, r: Rect) {
        let (curves, ends) = self.curves();
        if curves.is_empty() {
            return;
        }
        let below = Self::parts(r, true)[1];
        cx.list().fill_rect(below, kit::CANVAS.with_alpha(0.6));
        let zero = Self::y(below, ends, 0.0).round();
        let ground = Rect::new(Self::x(r, 0.0), zero, Self::x(r, 1.0), zero + 1.0);
        cx.list().fill_rect(ground, kit::WIRE.with_alpha(0.5));
        let chosen = self.key.get();
        self.values.resize_with(curves.len(), TextCache::default);
        let inks = [kit::GO, kit::SELECTED, kit::CARE, kit::TITLE];
        for (nth, (i, course)) in curves.iter().enumerate() {
            let ink = inks[nth % inks.len()];
            let place = |part: f32| {
                let to = ae_gem_animation::at(&course.keys, part, None).unwrap_or(0.0);
                Point::new(Self::x(r, part), Self::y(below, ends, to))
            };
            let steps = ((below.width() / 5.0) as usize).clamp(2, 400);
            let mut from = place(0.0);
            for step in 1..=steps {
                let to = place(step as f32 / steps as f32);
                cx.list().line(from, to, 1.5, ink.with_alpha(0.85));
                from = to;
            }
            for (k, key) in course.keys.iter().enumerate() {
                let at = Point::new(Self::x(r, key.at), Self::y(below, ends, key.to));
                let is_chosen = chosen == Some([*i, k]);
                let half = if is_chosen { 5.0 } else { 3.5 };
                let knob = Rect::from_xywh(at.x - half, at.y - half, 2.0 * half, 2.0 * half);
                let ink = if is_chosen { kit::EDGE } else { ink };
                cx.list().fill_rounded_rect(knob, half, ink);
            }
            let left = r.x() + SIDE + 6.0 + nth as f32 * 90.0;
            let ends = [left, left + 84.0];
            let name = &mut self.values[nth];
            kit::line(cx, name, &course.value, ends, below.y() + 9.0, ink);
        }
    }
    fn remove(&self) -> bool {
        if let Some([course, key]) = self.key.get_untracked() {
            self.key.set(None);
            self.open.edit("", |g| {
                let Some(curve) = g.curves.get_mut(course) else {
                    return;
                };
                if key < curve.keys.len() {
                    curve.keys.remove(key);
                }
                if curve.keys.is_empty() {
                    g.curves.remove(course);
                }
            });
            return true;
        }
        let Some(i) = self.open.moment.get_untracked() else {
            return false;
        };
        self.open.moment.set(None);
        self.open.edit("", |g| {
            if i < g.events.len() {
                g.events.remove(i);
            }
        });
        true
    }
    fn drag(&self, r: Rect, at: Point) {
        let part = rounded(Self::part(r, at.x));
        match self.held {
            Held::Nothing => {}
            Held::Place => {
                if let Some(motion) = untrack(|| self.open.on_timeline()) {
                    self.open.seek(&motion, Self::part(r, at.x));
                }
            }
            Held::Moment(i) => self.open.edit(&format!("moment {i}"), |g| {
                if let Some(event) = g.events.get_mut(i) {
                    // One that goes on keeps its length.
                    let lasts = event.until.map(|until| until - event.at);
                    event.at = part.min(1.0 - lasts.unwrap_or(0.0));
                    event.until = lasts.map(|lasts| rounded(event.at + lasts));
                }
            }),
            Held::End(i) => self.open.edit(&format!("end {i}"), |g| {
                if let Some(event) = g.events.get_mut(i) {
                    event.until = Some(part.max(event.at + 0.01).min(1.0));
                }
            }),
            Held::Key([course, key]) => {
                let (curves, ends) = untrack(|| self.curves());
                let below = Self::parts(r, !curves.is_empty())[1];
                let to = (Self::value(below, ends, at.y) * 100.0).round() / 100.0;
                self.open.edit(&format!("key {course} {key}"), |g| {
                    let Some(curve) = g.curves.get_mut(course) else {
                        return;
                    };
                    // Between those beside it.
                    let before = key.checked_sub(1).and_then(|k| curve.keys.get(k));
                    let low = before.map_or(0.0, |k| k.at);
                    let high = curve.keys.get(key + 1).map_or(1.0, |k| k.at);
                    if let Some(key) = curve.keys.get_mut(key) {
                        (key.at, key.to) = (part.max(low).min(high), to);
                    }
                });
            }
        }
    }
}

impl Widget for Track {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
        let Some(motion) = self.open.on_timeline() else {
            return;
        };
        let motions = self.open.motions.get();
        let length = motions
            .as_ref()
            .and_then(|m| Some(m.all[m.find(&motion)?].length));
        let length = length.unwrap_or(1.0).max(0.01);
        // Lines that are far enough from each other to have numbers.
        let wide = r.width() - 2.0 * SIDE;
        let steps = [0.05, 0.1, 0.2, 0.5, 1.0, 2.0, 5.0, 10.0, 30.0, 60.0];
        let step = steps
            .into_iter()
            .find(|s| s / length * wide > 46.0)
            .unwrap_or(60.0);
        let count = (length / step) as usize + 1;
        self.numbers.resize_with(count, TextCache::default);
        for (i, cache) in self.numbers.iter_mut().enumerate() {
            let time = i as f32 * step;
            let x = Self::x(r, time / length).round();
            let line = Rect::new(x, r.y() + RULER, x + 1.0, r.max.y);
            cx.list().fill_rect(line, kit::CANVAS);
            let digits = if step < 0.1 { 2 } else { 1 };
            let text = format!("{time:.digits$}");
            let left = x - kit::width(&text) / 2.0;
            kit::line(
                cx,
                cache,
                &text,
                [left, r.max.x],
                r.y() + RULER / 2.0,
                kit::LABEL,
            );
        }
        let ends = Rect::new(
            Self::x(r, 0.0),
            r.y() + RULER,
            Self::x(r, 1.0),
            r.y() + RULER + 1.0,
        );
        cx.list().fill_rect(ends, kit::WIRE);
        self.paint_curves(cx, r);
        let has_curves = !self.curves().0.is_empty();
        let above = Self::parts(r, has_curves)[0];
        let chosen = self.open.moment.get();
        let moments = self.moments();
        self.names.resize_with(moments.len(), TextCache::default);
        for (nth, ((i, part, until, name), cache)) in
            moments.iter().zip(&mut self.names).enumerate()
        {
            let x = Self::x(r, *part);
            let ink = if chosen == Some(*i) {
                kit::EDGE
            } else {
                kit::CARE
            };
            let line = Rect::new(x.round(), above.y(), x.round() + 1.0, above.max.y);
            cx.list().fill_rect(line, ink.with_alpha(0.55));
            // In three heights, so that names do not lie over each other.
            let y = above.y() + 14.0 + (nth % 3) as f32 * 18.0;
            if let Some(until) = until {
                let end = Self::x(r, *until);
                let band = Rect::new(x, y - 8.0, end, y + 8.0);
                cx.list().fill_rounded_rect(band, 3.0, ink.with_alpha(0.22));
                let edge = Rect::new(end - 2.0, y - 8.0, end, y + 8.0);
                cx.list().fill_rect(edge, ink);
            }
            self.icon
                .paint(cx, icons::MARK, Point::new(x + 8.0, y), 14.0, ink);
            kit::line(cx, cache, name, [x + 18.0, r.max.x], y, ink);
        }
        let live = self.open.live.with(|l| l.motion.clone());
        if let Some((_, part)) = live.filter(|(name, _)| *name == motion) {
            let x = Self::x(r, part);
            let line = Rect::new(x - 0.75, r.y() + 4.0, x + 0.75, r.max.y);
            cx.list().fill_rect(line, kit::SELECTED);
            let knob = Rect::from_xywh(x - 4.5, r.y() + RULER - 6.0, 9.0, 9.0);
            cx.list().fill_rounded_rect(knob, 4.5, kit::SELECTED);
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        match event {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => {
                cx.request_focus();
                self.held = self.under(r, *position);
                let (moment, key) = match self.held {
                    Held::Moment(i) | Held::End(i) => (Some(i), None),
                    Held::Key(key) => (None, Some(key)),
                    _ => (None, None),
                };
                self.open.moment.set_if_changed(moment);
                self.key.set_if_changed(key);
                if self.held == Held::Place {
                    if *clicks == 2 && self.add_key_at(r, *position) {
                        return Propagation::Stop;
                    }
                    self.drag(r, *position);
                    if *clicks == 2 {
                        add(self.open, None);
                    }
                }
            }
            Event::PointerMove { position } => {
                if self.held == Held::Nothing {
                    match self.under(r, *position) {
                        Held::Moment(_) | Held::End(_) => {
                            cx.set_cursor(CursorIcon::ResizeHorizontal);
                        }
                        Held::Key(_) => cx.set_cursor(CursorIcon::Pointer),
                        _ => {}
                    }
                    return Propagation::Continue;
                }
                self.drag(r, *position);
            }
            Event::PointerUp { .. } | Event::WindowFocusLost => self.held = Held::Nothing,
            Event::Key(k)
                if k.pressed && (k.key.is(NamedKey::Delete) || k.key.is(NamedKey::Backspace)) =>
            {
                if !self.remove() {
                    return Propagation::Continue;
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn role(&self) -> Role {
        Role::Group
    }

    fn label(&self) -> Option<String> {
        Some("Timeline".into())
    }

    fn access_items(&self, r: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let all = untrack(|| self.moments()).into_iter();
        all.map(|(_, part, _, name)| AccessItem {
            role: Role::ListItem,
            label: format!("{name} at {part}"),
            rect: Rect::from_xywh(
                Self::x(r, part) - NEAR,
                r.y() + RULER,
                2.0 * NEAR,
                r.height() - RULER,
            ),
            state: AccessState::default(),
            ..Default::default()
        })
        .collect()
    }
}
