//! All layers and states of the graph below each other, with what runs at the moment.

use std::collections::BTreeSet;

use ae_editor::astra::layout::{Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, signal, untrack};
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::TextCache;
use ae_editor::astra::{Point, PointerButton, Rect};
use ae_editor::kit::{self, IconText, icons};
use ae_gem_animation::{Does, Graph, Machine};

use crate::open::{Live, Open};
use crate::place::{Place, running};
use crate::side::layer_name;

const HIGH: f32 = 24.0;
/// How much further in the states of another one are.
const IN: f32 = 14.0;

/// A layer or a state.
#[derive(Clone, Debug, PartialEq)]
struct Row {
    /// Where the state is. A layer is at its own top.
    place: Place,
    state: Option<usize>,
    name: String,
    depth: usize,
    /// Whether the states inside are shown, if there are some.
    is_open: Option<bool>,
    is_junction: bool,
    /// How much of its movement is done, if it runs, and for how many seconds.
    runs: Option<(f32, f32)>,
}

/// The list. A click selects a state where it is, and a double click goes inside.
pub fn outline(open: Open) -> Element {
    Element::new(Outline {
        open,
        shut: signal(BTreeSet::new()),
        near: None,
        texts: Vec::new(),
        icons: Vec::new(),
    })
}

struct Outline {
    open: Open,
    /// The whole names of states that are folded, with their layer.
    shut: Signal<BTreeSet<(usize, String)>>,
    near: Option<usize>,
    texts: Vec<[TextCache; 2]>,
    icons: Vec<IconText>,
}

fn rows(graph: &Graph, live: &Live, shut: &BTreeSet<(usize, String)>) -> Vec<Row> {
    let mut all = Vec::new();
    for (i, layer) in graph.layers.iter().enumerate() {
        let place = Place::layer(i);
        all.push(Row {
            place,
            state: None,
            name: layer_name(i, &layer.joint),
            depth: 0,
            is_open: None,
            is_junction: false,
            runs: None,
        });
        let runs = (
            live.parts.get(i).copied().unwrap_or(0.0),
            live.stays.get(i).copied().unwrap_or(0.0),
        );
        let now = live.states.get(i).map(|s| (s.as_str(), runs));
        add(&layer.machine, place, "", now, shut, &mut all);
    }
    all
}

fn add(
    machine: &Machine,
    place: Place,
    path: &str,
    now: Option<(&str, (f32, f32))>,
    shut: &BTreeSet<(usize, String)>,
    all: &mut Vec<Row>,
) {
    let runs = now.and_then(|(name, runs)| Some((running(machine, path, name)?, runs)));
    for (i, state) in machine.states.iter().enumerate() {
        let name = format!("{path}{}", state.name);
        let inner = match &state.does {
            Does::Inside(inner) => Some(inner),
            _ => None,
        };
        let is_open = inner.map(|_| !shut.contains(&(place.layer, name.clone())));
        all.push(Row {
            place,
            state: Some(i),
            name: state.name.clone(),
            depth: place.states().count() + 1,
            is_open,
            is_junction: state.does == Does::Junction,
            runs: runs.filter(|(state, _)| *state == i).map(|r| r.1),
        });
        if let Some(inner) = inner.filter(|_| is_open == Some(true)) {
            add(inner, place.inside(i), &(name + "/"), now, shut, all);
        }
    }
}

impl Outline {
    fn rows(&self) -> Vec<Row> {
        let live = if self.open.motion.with(Option::is_some) {
            Live::default()
        } else {
            self.open.live.get()
        };
        let shut = self.shut.get();
        self.open.graph.with(|g| rows(g, &live, &shut))
    }

    fn at(&self, r: Rect, y: f32) -> Option<(usize, Row)> {
        let i = ((y - r.y()) / HIGH).floor();
        let i = (i >= 0.0).then_some(i as usize)?;
        Some((i, untrack(|| self.rows()).into_iter().nth(i)?))
    }

    fn fold(&self, row: &Row) {
        let Some(state) = row.state else { return };
        let name = self.open.graph.with(|g| {
            let name = row.place.of(g)?.states.get(state)?.name.clone();
            Some(row.place.path(g) + &name)
        });
        let Some(name) = name else { return };
        self.shut.update(|shut| {
            let key = (row.place.layer, name);
            if !shut.remove(&key) {
                shut.insert(key);
            }
        });
    }
}

/// Where the arrow of a row is that folds it.
fn arrow(r: Rect, depth: usize) -> Rect {
    Rect::from_xywh(r.x() + 8.0 + depth as f32 * IN, r.y(), 16.0, r.height())
}

impl Widget for Outline {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let high = self.rows().len() as f32 * HIGH + 6.0;
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(high))
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let (rows, r) = (self.rows(), cx.rect());
        let (place, chosen) = (self.open.place.get(), self.open.chosen.get());
        self.texts.resize_with(rows.len(), Default::default);
        self.icons.resize_with(rows.len(), Default::default);
        for (i, row) in rows.iter().enumerate() {
            let at = Rect::from_xywh(r.x(), r.y() + i as f32 * HIGH, r.width(), HIGH);
            let is_chosen = row.place == place
                && match row.state {
                    Some(state) => chosen.contains(&crate::wires::card(state)),
                    None => chosen.is_empty(),
                };
            kit::ground(cx, at, is_chosen, self.near == Some(i));
            let middle = at.center().y;
            let ink = if row.runs.is_some() {
                kit::GO
            } else if row.state.is_none() || is_chosen {
                kit::TITLE
            } else {
                kit::TITLE.mix(kit::LABEL, 0.5)
            };
            let fold = arrow(at, row.depth);
            let icon = match (row.state, row.is_open) {
                (None, _) => icons::PERSON,
                (_, Some(true)) => icons::DOWN,
                (_, Some(false)) => icons::RIGHT,
                _ if row.is_junction => icons::GRAPH,
                _ => icons::PLAY,
            };
            let quiet = if row.runs.is_some() {
                kit::GO
            } else {
                kit::LABEL
            };
            self.icons[i].paint(cx, icon, fold.center(), 12.0, quiet);
            let [name, time] = &mut self.texts[i];
            let end = at.max.x - if row.runs.is_some() { 58.0 } else { 12.0 };
            kit::line(cx, name, &row.name, [fold.max.x + 6.0, end], middle, ink);
            if let Some((part, seconds)) = row.runs {
                let text = format!("{seconds:.1} s");
                let left = at.max.x - 14.0 - kit::width(&text);
                kit::line(cx, time, &text, [left, at.max.x], middle, kit::LABEL);
                let wide = (at.width() - 24.0) * part.clamp(0.0, 1.0);
                let bar = Rect::from_xywh(at.x() + 12.0, at.max.y - 2.0, wide, 1.5);
                cx.list().fill_rect(bar, kit::GO.with_alpha(0.7));
            }
        }
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerMove { position } => {
                let near = self.at(cx.rect(), position.y).map(|(i, _)| i);
                if near != self.near {
                    self.near = near;
                    cx.request_paint();
                }
                Propagation::Continue
            }
            Event::PointerLeave => {
                self.near = None;
                cx.request_paint();
                Propagation::Continue
            }
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } => {
                let r = cx.rect();
                let Some((i, row)) = self.at(r, position.y) else {
                    return Propagation::Continue;
                };
                let own = Rect::from_xywh(r.x(), r.y() + i as f32 * HIGH, r.width(), HIGH);
                if row.is_open.is_some() && arrow(own, row.depth).contains(*position) {
                    self.fold(&row);
                    return Propagation::Stop;
                }
                match row.state {
                    Some(state) if *clicks == 2 && row.is_open.is_some() => {
                        self.open.go_to(row.place.inside(state));
                    }
                    Some(state) => {
                        self.open.go_to(row.place);
                        self.open.choose([state]);
                    }
                    None => self.open.go_to(row.place),
                }
                Propagation::Stop
            }
            _ => Propagation::Continue,
        }
    }

    fn hit_test(&self, at: Point, rect: Rect) -> bool {
        rect.contains(at)
    }

    fn role(&self) -> Role {
        Role::List
    }

    fn label(&self) -> Option<String> {
        Some("Outline".into())
    }

    fn access_items(&self, rect: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let all = untrack(|| self.rows()).into_iter().enumerate();
        all.map(|(i, row)| AccessItem {
            role: Role::ListItem,
            label: format!("Outline: {}", row.name),
            rect: Rect::from_xywh(rect.x(), rect.y() + i as f32 * HIGH, rect.width(), HIGH),
            state: AccessState::default(),
            ..Default::default()
        })
        .collect()
    }
}
