//! A movement from its beginning to its end, with the moments that scripts hear.

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::untrack;
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::{Dynamic, Flex, TextCache};
use ae_editor::astra::{CursorIcon, NamedKey, Point, PointerButton, Rect};
use ae_editor::kit::{self, IconText, icons};
use ae_gem_animation::Moment;

use crate::fields::{head, text};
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
    let add = kit::button(icons::MARK, "Add a moment here", move |_| add(open));
    let back = kit::changing(
        move || (icons::GRAPH, open.motion.with(Option::is_none)),
        "Show what the graph does",
        move |_| {
            open.motion.set(None);
            open.preview.get_untracked().run(true);
        },
    );
    let name = Dynamic::new(
        move || open.moment.get(),
        move |moment| {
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
        held: Held::Nothing,
        numbers: Vec::new(),
        names: Vec::new(),
        icon: IconText::default(),
    });
    Element::new(Parts).children([head(says, [back, play, add]), name.into(), track])
}

fn add(open: Open) {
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
            name: "step".into(),
        });
    });
    open.moment.set(Some(new));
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
}

struct Track {
    open: Open,
    held: Held,
    numbers: Vec<TextCache>,
    names: Vec<TextCache>,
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
    fn moments(&self) -> Vec<(usize, f32, String)> {
        let Some(motion) = self.open.on_timeline() else {
            return Vec::new();
        };
        self.open.graph.with(|g| {
            let all = g.events.iter().enumerate();
            all.filter(|(_, e)| e.motion == motion)
                .map(|(i, e)| (i, e.at, e.name.clone()))
                .collect()
        })
    }
    fn moment_at(&self, r: Rect, at: Point) -> Option<usize> {
        let all = untrack(|| self.moments()).into_iter();
        let near = all.map(|(i, part, _)| (i, (Self::x(r, part) - at.x).abs()));
        let near = near.filter(|(_, d)| *d < NEAR && at.y > r.y() + RULER);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(i, _)| i)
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
        let chosen = self.open.moment.get();
        let moments = self.moments();
        self.names.resize_with(moments.len(), TextCache::default);
        for (nth, ((i, part, name), cache)) in moments.iter().zip(&mut self.names).enumerate() {
            let x = Self::x(r, *part);
            let ink = if chosen == Some(*i) {
                kit::EDGE
            } else {
                kit::CARE
            };
            let line = Rect::new(x.round(), r.y() + RULER, x.round() + 1.0, r.max.y);
            cx.list().fill_rect(line, ink.with_alpha(0.55));
            // In three heights, so that names do not lie over each other.
            let y = r.y() + RULER + 14.0 + (nth % 3) as f32 * 18.0;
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
                let moment = self.moment_at(r, *position);
                self.open.moment.set_if_changed(moment);
                let Some(motion) = untrack(|| self.open.on_timeline()) else {
                    return Propagation::Stop;
                };
                self.held = moment.map_or(Held::Place, Held::Moment);
                if moment.is_none() {
                    self.open.seek(&motion, Self::part(r, position.x));
                    if *clicks == 2 {
                        add(self.open);
                    }
                }
            }
            Event::PointerMove { position } => match self.held {
                Held::Nothing => {
                    if self.moment_at(r, *position).is_some() {
                        cx.set_cursor(CursorIcon::ResizeHorizontal);
                    }
                    return Propagation::Continue;
                }
                Held::Place => {
                    if let Some(motion) = untrack(|| self.open.on_timeline()) {
                        self.open.seek(&motion, Self::part(r, position.x));
                    }
                }
                Held::Moment(i) => {
                    let at = rounded(Self::part(r, position.x));
                    self.open.edit(&format!("moment {i}"), |g| {
                        if let Some(event) = g.events.get_mut(i) {
                            event.at = at;
                        }
                    });
                }
            },
            Event::PointerUp { .. } | Event::WindowFocusLost => self.held = Held::Nothing,
            Event::Key(k)
                if k.pressed && (k.key.is(NamedKey::Delete) || k.key.is(NamedKey::Backspace)) =>
            {
                let Some(i) = self.open.moment.get_untracked() else {
                    return Propagation::Continue;
                };
                self.open.moment.set(None);
                self.open.edit("", |g| {
                    if i < g.events.len() {
                        g.events.remove(i);
                    }
                });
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
        all.map(|(_, part, name)| AccessItem {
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
