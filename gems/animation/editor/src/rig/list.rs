//! What can have keys: hands and feet, joints, and the shapes of a face with sliders.

use std::sync::Arc;

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, untrack};
use ae_editor::astra::ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget,
};
use ae_editor::astra::widgets::{Dynamic, Flex, Slider, TextCache};
use ae_editor::astra::{Point, PointerButton, Rect};
use ae_editor::kit::{self, IconText, icons};

use super::edit::{self, Control};
use super::grips::depth;
use super::work::Work;

const HIGH: f32 = 24.0;

pub fn list(work: Work, search: Signal<String>) -> Element {
    let made = Dynamic::new(
        move || {
            let motions = work.motions.get();
            let names = motions.map(|m| m.shapes.clone()).unwrap_or_default();
            let search = search.get().to_lowercase();
            let is_found = |name: &String| name.to_lowercase().contains(&search);
            let keyed = work.open.with(|d| edit::controls(&d.0));
            // Both sides together, and one of them if somebody searches or it has keys.
            let is_seen = |name: &String| {
                !search.is_empty()
                    || edit::both(&names, name).is_none()
                    || keyed.contains(&Control::Shape(name.clone()))
            };
            let mut all: Vec<String> = Vec::new();
            for name in &names {
                let both = edit::both(&names, name);
                for name in both.iter().chain([name].into_iter().filter(|n| is_seen(n))) {
                    if is_found(name) && !all.contains(name) {
                        all.push(name.clone());
                    }
                }
            }
            all
        },
        move |names| {
            let joints = Element::new(Joints {
                work,
                search,
                near: None,
                texts: Vec::new(),
            });
            let shapes: Vec<_> = untrack(|| names.iter().filter_map(|n| shape(work, n)).collect());
            Flex::column().with(std::iter::once(joints).chain(shapes))
        },
    );
    made.into()
}

/// The slider of a shape. Moving it puts a key at the time that is shown.
fn shape(work: Work, name: &str) -> Option<Element> {
    let control = Control::Shape(name.to_owned());
    let (read, write) = (control.clone(), name.to_owned());
    let value = work.open.bind(
        format!("shape {name}"),
        move |doc| {
            let time = work.sheet.time.get();
            Some(f64::from(edit::now(&doc.0, &read, time).1.x))
        },
        move |doc, value: f64| {
            let time = work.sheet.time.get();
            edit::set_shape(&mut doc.0, &write, time, value as f32);
        },
    )?;
    let slider = Slider::new(name.to_owned(), value, 0.0..=1.0).precision(2);
    let key = kit::changing(
        {
            let control = control.clone();
            move || {
                let has = work.open.with(|d| !edit::times(&d.0, &control).is_empty());
                (icons::MARK, has)
            }
        },
        "Put a key for this shape",
        move |_| {
            work.choose(&control);
            work.add_key(&control, work.sheet.time.get_untracked());
        },
    );
    Some(Element::new(Shape).children([slider.into(), key]))
}

struct Shape;
impl Widget for Shape {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(28.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let slider = Rect::new(r.x() + 10.0, r.y() + 2.0, r.max.x - 36.0, r.max.y - 2.0);
        cx.place_child(0, slider);
        cx.place_child(1, Rect::from_xywh(r.max.x - 32.0, r.y() + 2.0, 24.0, 24.0));
    }
}

/// Hands, feet and joints, as they hang on each other.
struct Joints {
    work: Work,
    search: Signal<String>,
    near: Option<usize>,
    texts: Vec<(IconText, TextCache)>,
}

impl Joints {
    fn all(&self) -> Vec<(Control, usize)> {
        let search = self.search.get().to_lowercase();
        let Some(motions) = self.work.motions.get() else {
            return Vec::new();
        };
        let motions = Arc::as_ref(&motions);
        let all = edit::all(motions).into_iter();
        let all = all.filter(|c| !matches!(c, Control::Shape(_)));
        let all = all.filter(|c| c.title().to_lowercase().contains(&search));
        let deep = |c: &Control| match c {
            // Who searches sees no tree.
            Control::Joint(_) if search.is_empty() => depth(motions, c),
            _ => 0,
        };
        all.map(|c| (deep(&c), c))
            .map(|(deep, c)| (c, deep))
            .collect()
    }
    fn at(&self, r: Rect, y: f32) -> Option<usize> {
        let i = ((y - r.y()) / HIGH).floor();
        (i >= 0.0).then_some(i as usize)
    }
}

impl Widget for Joints {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.all().len() as f32 * HIGH;
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let (all, search) = (self.all(), self.search.get().to_lowercase());
        let own = self.work.control();
        let keyed = self.work.open.with(|d| edit::controls(&d.0));
        let r = cx.rect();
        self.texts.resize_with(all.len(), Default::default);
        for (i, ((control, deep), (sign, text))) in all.iter().zip(&mut self.texts).enumerate() {
            let row = Rect::from_xywh(r.x(), r.y() + i as f32 * HIGH, r.width(), HIGH);
            let is_own = own.as_ref() == Some(control);
            kit::ground(cx, row, is_own, self.near == Some(i));
            let left = row.x() + 14.0 + (*deep).min(12) as f32 * 7.0;
            let (icon, color) = control.look();
            let has_keys = keyed.contains(control);
            let color = if has_keys { color } else { kit::WIRE };
            let middle = row.center().y;
            sign.paint(cx, icon, Point::new(left + 6.0, middle), 14.0, color);
            let ink = if is_own || has_keys {
                kit::TITLE
            } else {
                kit::TITLE.mix(kit::LABEL, 0.5)
            };
            let room = [left + 18.0, row.max.x - 10.0];
            let title = control.title();
            kit::found(cx, text, (&title, &search), room, middle, ink);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerMove { position } => {
                let near = self.at(cx.rect(), position.y);
                if near != self.near {
                    self.near = near;
                    cx.request_paint();
                }
                return Propagation::Continue;
            }
            Event::PointerLeave => {
                self.near = None;
                cx.request_paint();
                return Propagation::Continue;
            }
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => {
                let i = self.at(cx.rect(), position.y);
                let own = i.and_then(|i| untrack(|| self.all()).into_iter().nth(i));
                let Some((control, _)) = own else {
                    return Propagation::Continue;
                };
                self.work.choose(&control);
                if *clicks == 2 {
                    let time = self.work.sheet.time.get_untracked();
                    self.work.add_key(&control, time);
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn hit_test(&self, at: Point, rect: Rect) -> bool {
        rect.contains(at)
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some("Joints of the model".into())
    }
    fn access_items(&self, r: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let all = untrack(|| self.all()).into_iter().enumerate();
        all.map(|(i, (control, _))| AccessItem {
            role: Role::ListItem,
            label: control.title(),
            rect: Rect::from_xywh(r.x(), r.y() + i as f32 * HIGH, r.width(), HIGH),
            state: AccessState::default(),
            ..Default::default()
        })
        .collect()
    }
}
