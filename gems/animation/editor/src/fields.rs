//! Fields that show something of the graph and change it.

use std::rc::Rc;

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, effect, signal, untrack};
use ae_editor::astra::ui::{ArrangeCx, Element, MeasureCx, PaintCx, Widget};
use ae_editor::astra::widgets::{NumberField, TextCache, TextField, Toggle};
use ae_editor::astra::{Color, Rect};
use ae_editor::kit;
use ae_gem_animation::Graph;

use crate::open::Open;

/// A signal that is always what the graph says, and changes it when it is set. None if the graph
/// has nothing like it. `key` says what is changed, so that dragging is one step to undo.
pub fn bind<T: Clone + PartialEq + 'static>(
    open: Open,
    key: String,
    read: impl Fn(&Graph) -> Option<T> + 'static,
    write: impl Fn(&mut Graph, T) + 'static,
) -> Option<Signal<T>> {
    let now = Rc::new(move || open.graph.with(|g| read(g)));
    let value = signal(untrack(|| now())?);
    let seen = Rc::clone(&now);
    effect(move || {
        if let Some(now) = seen() {
            untrack(|| value.set_if_changed(now));
        }
    });
    effect(move || {
        let new = value.get();
        untrack(|| {
            if now().is_some_and(|now| now != new) {
                open.edit(&key, |g| write(g, new));
            }
        });
    });
    Some(value)
}

/// A number.
pub fn number(
    open: Open,
    name: String,
    [low, high]: [f64; 2],
    read: impl Fn(&Graph) -> Option<f32> + 'static,
    write: impl Fn(&mut Graph, f32) + 'static,
) -> Option<Element> {
    let value = bind(
        open,
        name.clone(),
        move |g| read(g).map(f64::from),
        move |g, v: f64| write(g, v as f32),
    )?;
    let field = NumberField::new(name, value, low..=high);
    Some(field.precision(2).unlabelled().into())
}

/// On or off.
pub fn switch(
    open: Open,
    name: String,
    read: impl Fn(&Graph) -> Option<bool> + 'static,
    write: impl Fn(&mut Graph, bool) + 'static,
) -> Option<Element> {
    let value = bind(open, String::new(), read, write)?;
    Some(Toggle::new(value).named(name).into())
}

/// A name or another text.
pub fn text(
    open: Open,
    name: String,
    read: impl Fn(&Graph) -> Option<String> + 'static,
    write: impl Fn(&mut Graph, String) + 'static,
) -> Option<Element> {
    let value = bind(open, name.clone(), read, write)?;
    Some(TextField::new(value).named(name).into())
}

/// One of several names. If the graph has another one, it is in the list too.
pub fn one_of(
    open: Open,
    name: &'static str,
    mut names: Vec<String>,
    read: impl Fn(&Graph) -> Option<String> + 'static,
    write: impl Fn(&mut Graph, String) + 'static,
) -> Option<Element> {
    let now = untrack(|| open.graph.with(|g| read(g)))?;
    if !names.contains(&now) {
        names.push(now);
    }
    let all: Rc<[String]> = names.into();
    let known = Rc::clone(&all);
    let index = bind(
        open,
        String::new(),
        move |g| read(g).and_then(|n| known.iter().position(|k| *k == n)),
        {
            let all = Rc::clone(&all);
            move |g, i: usize| {
                if let Some(name) = all.get(i) {
                    write(g, name.clone());
                }
            }
        },
    )?;
    let shown: Vec<&str> = all
        .iter()
        .map(|n| if n.is_empty() { "None" } else { n })
        .collect();
    Some(kit::choice(name, &shown, index))
}

/// How high a row is.
pub const HIGH: f32 = 34.0;
/// Room for the name in front of a field.
const NAME: f32 = 92.0;

/// A row of fields beside each other, with a name in front if there is one.
struct Row {
    name: String,
    /// A share of the room, or pixels if it is less than 0.
    widths: Vec<f32>,
    text: TextCache,
}

/// Fields beside each other. A width is a share of the room, or pixels if it is less than 0.
pub fn row(name: impl Into<String>, fields: Vec<(f32, Element)>) -> Element {
    let (widths, fields): (Vec<_>, Vec<_>) = fields.into_iter().unzip();
    Element::new(Row {
        name: name.into(),
        widths,
        text: TextCache::default(),
    })
    .children(fields)
}

/// One field with a name.
pub fn named(name: &str, field: Option<Element>) -> Option<Element> {
    Some(row(name, vec![(1.0, field?)]))
}

impl Widget for Row {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(HIGH))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        const GAP: f32 = 6.0;
        let r = cx.rect();
        let left = r.x() + 12.0 + if self.name.is_empty() { 0.0 } else { NAME };
        let gaps = GAP * self.widths.len().saturating_sub(1) as f32;
        let fixed: f32 = self.widths.iter().filter(|w| **w < 0.0).map(|w| -w).sum();
        let shares: f32 = self.widths.iter().filter(|w| **w > 0.0).sum();
        let room = (r.max.x - 12.0 - left - gaps - fixed).max(0.0);
        let mut x = left;
        for (i, width) in self.widths.iter().enumerate() {
            let wide = if *width < 0.0 {
                -width
            } else {
                room * width / shares.max(1e-3)
            };
            let high = cx.child_hints()[i].height.preferred.min(HIGH - 4.0);
            let high = if high > 0.0 { high } else { HIGH - 6.0 };
            let place = Rect::from_xywh(x, r.y() + (HIGH - high) / 2.0, wide, high);
            cx.place_child(i, place);
            x += wide + GAP;
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if !self.name.is_empty() {
            let r = cx.rect();
            let room = [r.x() + 12.0, r.x() + 8.0 + NAME];
            let ink = kit::LABEL.mix(kit::TITLE, 0.4);
            kit::line(cx, &mut self.text, &self.name, room, r.center().y, ink);
        }
    }
}

type Said = Box<dyn Fn() -> (String, Color)>;
/// A heading with buttons at its end.
struct Head {
    says: Said,
    buttons: usize,
    text: TextCache,
}

/// A heading that can change, with buttons at its end.
pub fn head(
    says: impl Fn() -> (String, Color) + 'static,
    buttons: impl IntoIterator<Item = Element>,
) -> Element {
    let buttons: Vec<Element> = buttons.into_iter().collect();
    Element::new(Head {
        says: Box::new(says),
        buttons: buttons.len(),
        text: TextCache::default(),
    })
    .children(buttons)
}

/// A heading that stays the same.
pub fn title(text: impl Into<String>, buttons: impl IntoIterator<Item = Element>) -> Element {
    let text = text.into();
    head(move || (text.clone(), kit::TITLE), buttons)
}

impl Head {
    const BUTTON: f32 = 26.0;
}
impl Widget for Head {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(HIGH))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let count = cx.child_count();
        for i in 0..count {
            let x = r.max.x - 8.0 - Self::BUTTON * (count - i) as f32;
            let y = r.center().y - Self::BUTTON / 2.0;
            cx.place_child(i, Rect::from_xywh(x, y, Self::BUTTON, Self::BUTTON));
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::CARD);
        let (text, ink) = (self.says)();
        let end = r.max.x - 12.0 - Self::BUTTON * self.buttons as f32;
        kit::line(
            cx,
            &mut self.text,
            &text,
            [r.x() + 12.0, end],
            r.center().y,
            ink,
        );
    }
}
