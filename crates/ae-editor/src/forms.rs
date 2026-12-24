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

/// How high the bar at the top of a panel is.
const BAR: f32 = 34.0;
/// The room for a button of it.
const BUTTON: f32 = 28.0;

/// The bar at the top of a panel with a file, for [`Opened::element`](crate::Opened::element): a
/// button to open files, the name of the one that is open, and groups of other buttons. Those are
/// only there while a file is open. `wrong` is said behind them.
pub fn bar(
    open: Element,
    path: impl Fn() -> Option<String> + 'static,
    hint: &'static str,
    groups: Vec<Vec<Element>>,
    wrong: impl Fn() -> Option<String> + 'static,
) -> Element {
    let sizes = groups.iter().map(Vec::len).collect();
    let bar = Bar {
        path: Box::new(path),
        hint,
        sizes,
        wrong: Box::new(wrong),
        texts: Default::default(),
    };
    let buttons = groups.into_iter().flatten();
    Element::new(bar).children([open].into_iter().chain(buttons))
}

type Maybe = Box<dyn Fn() -> Option<String>>;
struct Bar {
    path: Maybe,
    hint: &'static str,
    sizes: Vec<usize>,
    wrong: Maybe,
    texts: [TextCache; 2],
}
impl Bar {
    fn name(&self) -> String {
        let path = (self.path)();
        let name = path.as_deref().and_then(|p| p.rsplit('/').next());
        name.unwrap_or(self.hint).to_owned()
    }
    /// Where the groups begin, from the left of the bar.
    fn begin(&self) -> f32 {
        38.0 + look::width(&self.name()) + 14.0
    }
}
impl Widget for Bar {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        // The name has to be asked here too, so that the buttons move along with it.
        let _ = self.name();
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(BAR))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let place = |x: f32| Rect::from_xywh(x, r.center().y - 13.0, 26.0, 26.0);
        cx.place_child(0, place(r.x() + 8.0));
        let is_open = (self.path)().is_some();
        let (mut x, mut i) = (r.x() + self.begin(), 1);
        for size in &self.sizes {
            for _ in 0..*size {
                cx.place_child(i, if is_open { place(x) } else { Rect::ZERO });
                x += BUTTON;
                i += 1;
            }
            x += 12.0;
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::BAR);
        let (name, middle) = (self.name(), r.center().y);
        let wide: f32 = self
            .sizes
            .iter()
            .map(|size| *size as f32 * BUTTON + 12.0)
            .sum();
        let after = r.x() + self.begin() + wide;
        let [title, wrong] = &mut self.texts;
        rows::line(
            cx,
            title,
            &name,
            [r.x() + 38.0, r.max.x],
            middle,
            look::TITLE,
        );
        if let Some(text) = (self.wrong)() {
            let room = [after, r.max.x - 10.0];
            rows::line(cx, wrong, &text, room, middle, look::WRONG);
        }
    }
}

/// Things that lie over each other in the same place, the last one on top.
pub fn over(all: impl IntoIterator<Item = Element>) -> Element {
    Element::new(Over(false)).children(all)
}

/// The ground of a panel, with something on it.
pub fn plain(child: Element) -> Element {
    Element::new(Over(true)).child(child)
}

/// Whether it has a ground.
struct Over(bool);
impl Widget for Over {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        (0..cx.child_count()).for_each(|i| cx.place_child(i, r));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.0 {
            let r = cx.rect();
            cx.list().fill_rect(r, look::BAR);
        }
    }
}
