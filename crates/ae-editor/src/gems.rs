//! The gems that the project is built with, and what each of them costs.

use crate::document::Document;
use crate::look::{self, IconText};
use crate::rows::{self, HIGH};
use astra::layout::{Extent, SizeHint};
use astra::ui::{Element, MeasureCx, PaintCx, Role, Widget};
use astra::widgets::{ScrollArea, TextCache};
use astra::{Point, Rect};

pub fn gems(document: Document) -> Element {
    ScrollArea::new().auto_hide().with(List {
        document,
        slots: vec![],
    })
}
#[derive(Default)]
struct Slot {
    icon: IconText,
    texts: [TextCache; 3],
}
struct List {
    document: Document,
    slots: Vec<Slot>,
}
impl Widget for List {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let count = self.document.stage(|s| s.gems().len());
        let high = count as f32 * HIGH + 16.;
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(high, high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let _ = self.document.running.get();
        let _ = self.document.pulse.get();
        let r = cx.rect();
        let mut gems = self.document.stage(|s| s.gems());
        gems.sort_by_key(|(gem, _)| gem.name);
        let most = gems
            .iter()
            .map(|(_, t)| t.as_secs_f32())
            .fold(0.001, f32::max);
        self.slots.resize_with(gems.len(), Slot::default);
        for (i, ((gem, time), slot)) in gems.iter().zip(&mut self.slots).enumerate() {
            let row = rows::row(r, HIGH, i);
            let (row, middle) = (row.translate(astra::Vec2::new(0., 8.)), row.center().y + 8.);
            let at = Point::new(row.x() + 22., middle);
            slot.icon.paint(cx, look::PART, at, 16., look::part("").1);
            let [name, version, cost] = &mut slot.texts;
            let middle_x = row.x() + (row.width() * 0.45).max(270.);
            let room = [row.x() + 38., middle_x - 70.];
            rows::line(cx, name, gem.name, room, middle, look::TITLE);
            let room = [middle_x - 60., middle_x];
            rows::line(cx, version, gem.version, room, middle, look::WIRE);
            let ms = time.as_secs_f32() * 1000.;
            let room = [middle_x + 10., row.max.x];
            let end = rows::line(cx, cost, &format!("{ms:.2} ms"), room, middle, look::LABEL);
            let left = end.max(middle_x + 75.);
            let wide = (row.max.x - 16. - left).max(0.) * (time.as_secs_f32() / most);
            let bar = Rect::from_xywh(left, middle - 3., wide, 6.);
            cx.list().fill_rounded_rect(bar, 3., look::SELECTED);
        }
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        let gems = self.document.stage(|s| s.gems());
        let names: Vec<_> = gems.iter().map(|(g, _)| g.to_string()).collect();
        Some(format!("Gems: {}", names.join(", ")))
    }
}
