//! Rows with names and fields, for what is set beside something.

use astra::layout::{Extent, SizeHint};
use astra::ui::{ArrangeCx, Element, MeasureCx, PaintCx, Widget};
use astra::widgets::TextCache;
use astra::{Color, Rect};

use crate::{look, rows};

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
            let ink = look::LABEL.mix(look::TITLE, 0.4);
            rows::line(cx, &mut self.text, &self.name, room, r.center().y, ink);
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
    head(move || (text.clone(), look::TITLE), buttons)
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
        cx.list().fill_rect(r, look::CARD);
        let (text, ink) = (self.says)();
        let end = r.max.x - 12.0 - Self::BUTTON * self.buttons as f32;
        rows::line(
            cx,
            &mut self.text,
            &text,
            [r.x() + 12.0, end],
            r.center().y,
            ink,
        );
    }
}
