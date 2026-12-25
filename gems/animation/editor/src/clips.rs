//! The movements of the model, in a list.

use std::cmp::Reverse;

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, untrack};
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::TextCache;
use ae_editor::astra::{Point, PointerButton, Rect};
use ae_editor::kit;
use ae_gem_animation::Does;

use crate::edit;
use crate::open::Open;
use crate::wires;

const HIGH: f32 = 26.0;

/// The movements whose names have the text of the search. A click shows one alone, and a double
/// click makes a state of it.
pub struct Clips {
    pub open: Open,
    pub search: Signal<String>,
    pub near: Option<usize>,
    pub texts: Vec<[TextCache; 2]>,
}

impl Clips {
    pub fn element(open: Open, search: Signal<String>) -> Element {
        Element::new(Self {
            open,
            search,
            near: None,
            texts: Vec::new(),
        })
    }

    /// Names and seconds.
    fn all(&self) -> Vec<(String, f32)> {
        let search = self.search.get().to_lowercase();
        self.open.motions.with(|m| {
            let all = m.iter().flat_map(|m| &m.all);
            let all = all.map(|m| (m.full_name(), m.length));
            let all = all.filter(|(name, _)| name.to_lowercase().contains(&search));
            let mut all: Vec<_> = all.collect();
            // Those that begin with it come first.
            all.sort_by_key(|(name, _)| {
                Reverse(!search.is_empty() && name.to_lowercase().starts_with(&search))
            });
            all
        })
    }

    fn at(&self, r: Rect, y: f32) -> Option<usize> {
        let i = ((y - r.y()) / HIGH).floor();
        (i >= 0.0 && i < untrack(|| self.all()).len() as f32).then_some(i as usize)
    }
}

/// Makes a state of a movement, in the middle below the others.
pub fn add_state(open: Open, motion: &str) {
    let place = open.cards.with(|c| {
        let all = c.cards.iter().map(|n| n.rect);
        all.reduce(Rect::union).unwrap_or(Rect::ZERO)
    });
    let at = [place.x(), place.max.y + 40.0];
    let mut new = 0;
    open.edit_here("", |machine| {
        wires::settle(machine);
        new = edit::add_state(machine, motion, Does::Motion(motion.into()), at);
    });
    open.motion.set(None);
    open.choose([new]);
}

impl Widget for Clips {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.all().len() as f32 * HIGH + 6.0;
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(high))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let (all, search) = (self.all(), self.search.get().to_lowercase());
        let r = cx.rect();
        let shown = self.open.motion.get();
        let seen = self
            .open
            .live
            .with(|l| l.motion.as_ref().map(|m| m.0.clone()));
        self.texts.resize_with(all.len(), Default::default);
        for (i, ((name, length), texts)) in all.iter().zip(&mut self.texts).enumerate() {
            let row = Rect::from_xywh(r.x(), r.y() + i as f32 * HIGH, r.width(), HIGH);
            let is_shown = shown.as_ref() == Some(name);
            kit::ground(cx, row, is_shown, self.near == Some(i));
            let middle = row.center().y;
            let [title, time] = texts;
            let ink = if is_shown || seen.as_ref() == Some(name) {
                kit::TITLE
            } else {
                kit::TITLE.mix(kit::LABEL, 0.5)
            };
            let room = [row.x() + 14.0, row.max.x - 56.0];
            kit::found(cx, title, (name, &search), room, middle, ink);
            let time_text = format!("{length:.1} s");
            let left = row.max.x - 14.0 - kit::width(&time_text);
            kit::line(cx, time, &time_text, [left, row.max.x], middle, kit::LABEL);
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
                let Some((name, _)) = i.and_then(|i| untrack(|| self.all()).into_iter().nth(i))
                else {
                    return Propagation::Continue;
                };
                if *clicks == 2 {
                    add_state(self.open, &name);
                } else if self.open.motion.with(|m| m.as_ref() == Some(&name)) {
                    // The graph again.
                    self.open.motion.set(None);
                } else {
                    self.open.preview.get_untracked().run(true);
                    self.open.motion.set(Some(name));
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
        Some("Movements".into())
    }

    fn access_items(&self, rect: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let all = untrack(|| self.all()).into_iter().enumerate();
        all.map(|(i, (label, _))| AccessItem {
            role: Role::ListItem,
            label,
            rect: Rect::from_xywh(rect.x(), rect.y() + i as f32 * HIGH, rect.width(), HIGH),
            state: AccessState::default(),
            ..Default::default()
        })
        .collect()
    }
}
