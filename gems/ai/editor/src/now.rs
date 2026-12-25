//! What somebody in the game does at the moment, and why.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::ui::{ArrangeCx, Element, EventCx, MeasureCx, PaintCx, Widget};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, ScrollArea, TextCache};
use ae_editor::astra::{Color, Rect};
use ae_editor::kit::{self, Pictured, icons};
use ae_gem_ai::mind::Behaviour;

use crate::wires;
use crate::work::Work;

/// The height of a line.
const LINE: f32 = 20.0;

/// The part of the panel below the settings.
pub fn now(work: Work) -> Element {
    let choose = kit::button(icons::PERSON, "Choose who is shown", move |cx| {
        let crowd = work.crowd.get_untracked();
        let now = work.live.get_untracked().who.map(|w| w.0);
        let auto = move |_: &mut EventCx<'_>| work.picked.set(None);
        let auto = MenuEntry::item("Whoever is selected", None, auto);
        let mut entries = vec![auto, MenuEntry::separator()];
        entries.extend(crowd.all.into_iter().map(|(who, name)| {
            let pick = move |_: &mut EventCx<'_>| work.picked.set(Some(who));
            MenuEntry::item(name, None, pick)
                .icon(icons::PERSON)
                .selected(now == Some(who))
        }));
        Dropdown::new(entries)
            .searchable("Search objects", "Nobody has this name")
            .open(cx);
    });
    let says = move || {
        let who = work.live.with(|l| l.who.clone());
        let count = work.crowd.with(|c| c.count);
        match who {
            Some((_, name)) if count > 1 => (format!("{name}, one of {count}"), kit::GO),
            Some((_, name)) => (name, kit::GO),
            None => ("In the game".into(), kit::LABEL),
        }
    };
    let lines = Lines {
        work,
        texts: Vec::new(),
    };
    let head = kit::head(says, [choose]);
    Element::new(Below).children([head, ScrollArea::new().with(Element::new(lines))])
}

/// The first child has a height, and the second one gets the rest.
struct Below;
impl Widget for Below {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, Rect::from_xywh(r.x(), r.y(), r.width(), kit::HIGH));
        cx.place_child(1, Rect::new(r.x(), r.y() + kit::HIGH, r.max.x, r.max.y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
    }
}

struct Lines {
    work: Work,
    texts: Vec<[TextCache; 2]>,
}

/// Two texts beside each other, with their colours.
type Line = [(String, Color); 2];

/// Why a way was gone.
fn reason(it: &Behaviour, way: Option<usize>) -> String {
    match way.map(|w| it.ways.get(w)) {
        Some(Some(way)) => wires::way_words(way),
        Some(None) => String::new(),
        None => "chosen or sent".into(),
    }
}

impl Lines {
    fn lines(&self) -> Vec<Line> {
        let live = self.work.live.get();
        let mut lines = Vec::new();
        let mut line = |name: &str, text: String, ink: Color| {
            lines.push([(name.to_owned(), kit::LABEL), (text, ink)]);
        };
        if live.who.is_none() {
            let text = if self.work.desk.is_playing() {
                "Nobody follows this behaviour"
            } else {
                "Start the game to see who does what"
            };
            line(text, String::new(), kit::LABEL);
            return lines;
        }
        let path: Vec<&str> = live.path.iter().map(|(name, _)| &**name).collect();
        line("Is in", path.join(" / "), kit::TITLE);
        if !live.tasks.is_empty() {
            line("Does", live.tasks.join(", "), kit::TITLE);
        }
        for (name, value) in &live.values {
            line(name, value.clone(), kit::TITLE);
        }
        self.work.with(|it| {
            for step in live.trail.iter().rev() {
                let ago = format!("{:.1} s ago", step.ago);
                let why = reason(it, step.way);
                let text = match &step.from {
                    Some(from) => format!("{from} \u{2192} {}: {why}", step.to),
                    None => format!("begins in {}", step.to),
                };
                line(&ago, text, kit::LABEL.mix(kit::TITLE, 0.5));
            }
        });
        lines
    }
}

impl Widget for Lines {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.lines().len() as f32 * LINE + 12.0;
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        const NAME: f32 = 84.0;
        let r = cx.rect();
        let lines = self.lines();
        self.texts.resize_with(lines.len(), Default::default);
        for (i, (line, texts)) in lines.iter().zip(&mut self.texts).enumerate() {
            let y = r.y() + 6.0 + (i as f32 + 0.5) * LINE;
            let [(name, ink), (text, bright)] = line;
            let left = r.x() + 12.0;
            // One without a second text has all the room.
            let end = if text.is_empty() {
                r.max.x
            } else {
                left + NAME - 6.0
            };
            kit::line(cx, &mut texts[0], name, [left, end], y, *ink);
            kit::line(
                cx,
                &mut texts[1],
                text,
                [left + NAME, r.max.x - 8.0],
                y,
                *bright,
            );
        }
    }
    fn label(&self) -> Option<String> {
        let lines = untrack(|| self.lines()).into_iter();
        let words = lines.map(|[(name, _), (text, _)]| format!("{name} {text}"));
        Some(words.collect::<Vec<_>>().join("\n"))
    }
}
