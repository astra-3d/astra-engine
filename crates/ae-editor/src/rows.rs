//! Lists of any length: a bar on top, and rows below of which only those that are seen are
//! drawn.

use crate::look;
use astra::layout::{Align, Extent, SizeHint};
use astra::ui::{ArrangeCx, Element, MeasureCx, PaintCx, Widget};
use astra::widgets::{Flex, ScrollArea, TextCache, mark_found};
use astra::{Color, Insets, Point, Rect};
use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

/// Height of a row.
pub const HIGH: f32 = 24.;
/// Height of the bar.
pub const TOP: f32 = 40.;

/// The part of the window in which the rows are seen.
pub type Seen = Rc<Cell<Rect>>;

struct Framed {
    seen: Seen,
}
/// Rows that scroll below a bar with a field and buttons. The first child of the bar gets all
/// the room that the others leave.
pub fn framed(top: Vec<Element>, seen: &Seen, rows: impl Into<Element>) -> Element {
    let framed = Framed {
        seen: Rc::clone(seen),
    };
    let top = Flex::row()
        .spacing(4.)
        .padding(Insets::symmetric(10., 6.))
        .cross_align(Align::Center)
        .with(top);
    let rows = ScrollArea::new().auto_hide().with(rows);
    Element::new(framed).children([top, rows])
}
impl Widget for Framed {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let split = (r.y() + TOP).min(r.max.y);
        let rows = Rect::new(r.x(), split, r.max.x, r.max.y);
        self.seen.set(rows);
        cx.place_child(0, Rect::new(r.x(), r.y(), r.max.x, split));
        cx.place_child(1, rows);
    }
    fn paint(&mut self, _: &mut PaintCx<'_>) {}
}

/// Which of the rows in a rectangle are seen.
pub fn range(seen: &Seen, r: Rect, high: f32, count: usize) -> Range<usize> {
    let seen = seen.get();
    let first = ((seen.y() - r.y()) / high).floor().max(0.) as usize;
    let last = ((seen.max.y - r.y()) / high).ceil().max(0.) as usize;
    first.min(count)..last.min(count)
}
/// The row at a height.
pub fn row_at(r: Rect, high: f32, count: usize, y: f32) -> Option<usize> {
    let i = ((y - r.y()) / high).floor();
    (i >= 0. && (i as usize) < count).then_some(i as usize)
}
pub fn row(r: Rect, high: f32, i: usize) -> Rect {
    Rect::from_xywh(r.x(), r.y() + i as f32 * high, r.width(), high)
}
/// A line of text in the middle of a row, cut off where the room ends. Says where it ends.
pub fn line(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    text: &str,
    room: [f32; 2],
    middle: f32,
    ink: Color,
) -> f32 {
    found(cx, cache, (text, ""), room, middle, ink)
}
/// The same, with a mark behind what a search has found. It is searched in small letters.
pub fn found(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    (text, search): (&str, &str),
    [left, right]: [f32; 2],
    middle: f32,
    ink: Color,
) -> f32 {
    let room = (right - left).max(0.);
    let layout = cache.get_elided(cx.fonts(), text, &look::text(1.), room);
    let y = (middle - layout.size().height / 2.).round();
    let corner = Point::new(left.round(), y);
    mark_found(cx.list(), &layout, corner, text, search, look::FOUND);
    cx.list().text(corner, &layout, ink);
    left + layout.size().width
}
/// The ground of a row that is selected or under the pointer.
pub fn ground(cx: &mut PaintCx<'_>, row: Rect, selected: bool, near: bool) {
    let color = if selected {
        look::CHOSEN
    } else if near {
        look::CANVAS
    } else {
        return;
    };
    let ground = Rect::new(row.x() + 6., row.y() + 1., row.max.x - 6., row.max.y - 1.);
    cx.list().fill_rounded_rect(ground, 4., color);
}
/// As many caches as there are rows on the screen. Rows share them in turn, so scrolling
/// lays out only what comes into sight.
pub fn slot<'a, T: Default>(slots: &'a mut Vec<T>, i: usize, seen: &Range<usize>) -> &'a mut T {
    let count = (seen.len() + 2).max(slots.len()).max(1);
    slots.resize_with(count, T::default);
    &mut slots[i % count]
}
