//! What the engine and the game have said.

use crate::document::Document;
use crate::log::{self, Line};
use crate::look::{self, Icon, IconText};
use crate::parts::{button, drawn, search as search_field};
use crate::rows::{self, HIGH, Seen};
use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, signal, untrack};
use astra::ui::{Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget};
use astra::widgets::{Dialog, TextCache};
use astra::{Color, NamedKey, Point, PointerButton};
use std::rc::Rc;

const KINDS: [(Icon, Color, &str); 3] = [
    (look::ERROR, look::WRONG, "Show errors"),
    (look::WARNING, look::CARE, "Show warnings"),
    (look::INFO, look::LABEL, "Show everything else"),
];

pub fn console(document: Document) -> Element {
    let search = signal(String::new());
    let wanted = signal([true; 3]);
    let field = search_field(search, "Search", "Search the console");
    let kinds = [0, 1, 2].map(|i| {
        let (icon, color, name) = KINDS[i];
        let (mut glyph, mut text) = (IconText::default(), TextCache::default());
        let act = move |_: &mut EventCx<'_>| wanted.update(|w| w[i] = !w[i]);
        drawn(name, [50., 26.], act, move |cx, r, _| {
            let _ = document.log_round.get();
            let on = wanted.get()[i];
            let count = log::counts()[i];
            let color = if on && count > 0 { color } else { look::WIRE };
            let at = Point::new(r.x() + 12., r.center().y);
            glyph.paint(cx, icon, at, 17., color);
            let count = if count > 999 {
                "999+".into()
            } else {
                count.to_string()
            };
            let ink = if on { look::LABEL } else { look::WIRE };
            rows::line(
                cx,
                &mut text,
                &count,
                [r.x() + 24., r.max.x],
                r.center().y,
                ink,
            );
        })
    });
    let clear = button(look::TRASH, "Clear the console", move |_| {
        log::clear();
        document.log_round.set(log::round());
    });
    let seen = Seen::default();
    let list = List {
        document,
        search,
        wanted,
        seen: Rc::clone(&seen),
        chosen: None,
        over: None,
        slots: vec![],
    };
    let top = [field].into_iter().chain(kinds).chain([clear]);
    rows::framed(top.collect(), &seen, list)
}

#[derive(Default)]
struct Slot {
    icon: IconText,
    texts: [TextCache; 2],
}
struct List {
    document: Document,
    search: Signal<String>,
    wanted: Signal<[bool; 3]>,
    seen: Seen,
    chosen: Option<Line>,
    over: Option<Point>,
    slots: Vec<Slot>,
}
impl List {
    /// The newest first, so that nobody has to scroll to see what just happened.
    fn lines(&self) -> Vec<Line> {
        let _ = self.document.log_round.get();
        let (search, wanted) = (self.search.get().to_lowercase(), self.wanted.get());
        let mut lines = log::lines(|l| {
            wanted[log::kind(l.level)]
                && (search.is_empty()
                    || l.text.to_lowercase().contains(&search)
                    || l.from.to_lowercase().contains(&search))
        });
        lines.reverse();
        lines
    }
}
impl Widget for List {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.lines().len() as f32 * HIGH + 8.;
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(high, high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let lines = self.lines();
        let search = self.search.get().to_lowercase();
        let seen = rows::range(&self.seen, r, HIGH, lines.len());
        let over = self.over.filter(|_| cx.is_hovered());
        let near = over.and_then(|p| rows::row_at(r, HIGH, lines.len(), p.y));
        for i in seen.clone() {
            let (line, row) = (&lines[i], rows::row(r, HIGH, i));
            let middle = row.center().y;
            let chosen = self.chosen.as_ref() == Some(line);
            rows::ground(cx, row, chosen, near == Some(i));
            let slot = rows::slot(&mut self.slots, i, &seen);
            let kind = log::kind(line.level);
            let (icon, color, _) = KINDS[kind];
            slot.icon
                .paint(cx, icon, Point::new(row.x() + 22., middle), 16., color);
            let [text, from] = &mut slot.texts;
            let source = if line.times > 1 {
                format!("{} ×  {}", line.times, line.from)
            } else {
                line.from.clone()
            };
            let wide = look::width(&source).min(row.width() * 0.4);
            let left = row.max.x - 16. - wide;
            let room = [left, row.max.x];
            rows::found(cx, from, (&source, &search), room, middle, look::WIRE);
            let ink = if kind == 2 { look::TITLE } else { color };
            let first = line.text.lines().next().unwrap_or_default();
            let room = [row.x() + 38., left - 12.];
            rows::found(cx, text, (first, &search), room, middle, ink);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let lines = untrack(|| self.lines());
        match event {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => {
                let i = rows::row_at(cx.rect(), HIGH, lines.len(), position.y);
                self.chosen = i.map(|i| lines[i].clone());
                if let Some(line) = self.chosen.as_ref().filter(|_| *clicks == 2) {
                    Dialog::message(cx, &line.from, &line.text);
                }
                cx.request_focus();
                cx.request_paint();
            }
            Event::PointerMove { position } => {
                self.over = Some(*position);
                cx.request_paint();
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Enter) => match &self.chosen {
                Some(line) => Dialog::message(cx, &line.from, &line.text),
                None => return Propagation::Continue,
            },
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some("Console".into())
    }
}
