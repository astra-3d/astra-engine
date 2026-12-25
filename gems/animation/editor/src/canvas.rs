//! The states and ways as cards and arrows that can be drawn.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::time::Duration;

use ae_editor::astra::canvas::{Camera, Canvas, Frame};
use ae_editor::astra::layout::SizeHint;
use ae_editor::astra::reactive::{signal, untrack};
use ae_editor::astra::render::{Border, DisplayList};
use ae_editor::astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use ae_editor::astra::widgets::{Dropdown, Dynamic, MenuEntry, TextCache};
use ae_editor::astra::{Color, CursorIcon, Key, NamedKey, Point, PointerButton, Rect, Vec2};
use ae_editor::kit::{self, Pictured, icons};
use ae_gem_animation::{Does, Machine, State};

use crate::edit;
use crate::open::Open;
use crate::place::running;
use crate::wires::{self, Arrow, Card, Cards, Kind};

/// Half of a card, to put it below the pointer with its middle.
const HALF: Vec2 = Vec2 { x: 80.0, y: 24.0 };
/// How near the pointer has to be to an arrow or a dot.
const NEAR: f32 = 8.0;
/// How long an arrow shines after its way was gone.
const SHINES: Duration = Duration::from_millis(700);

/// The graph of the layer that is shown.
pub fn canvas(open: Open) -> Element {
    Dynamic::new(
        move || (open.path.get(), open.place.get()),
        move |_| Element::new(Board::new(open)),
    )
    .into()
}

struct Board {
    open: Open,
    canvas: Canvas<Cards>,
    /// What was painted last: where and how.
    view: Rc<Cell<Option<(Rect, Camera)>>>,
    /// A way that is drawn: its first card, and where the pointer is.
    draws: Rc<Cell<Option<(u64, Point)>>>,
    /// The arrow under the pointer.
    near: Rc<Cell<Option<Arrow>>>,
}

impl Board {
    fn new(open: Open) -> Self {
        let (view, draws, near) = <(Rc<Cell<_>>, Rc<Cell<_>>, Rc<Cell<_>>)>::default();
        let mut painter = Painter {
            open,
            view: Rc::clone(&view),
            draws: Rc::clone(&draws),
            near: Rc::clone(&near),
            texts: Vec::new(),
            state: None,
            gone: None,
        };
        let canvas = Canvas::new(
            open.cards,
            signal(None),
            open.chosen,
            move |cx, cards, frame| {
                painter.paint(cx, cards, frame);
            },
        );
        let canvas = canvas
            .on_move(move |cards, by| move_cards(open, cards, by))
            .named("States");
        Self {
            open,
            canvas,
            view,
            draws,
            near,
        }
    }

    /// Where a card is in the window.
    fn place(&self, card: u64) -> Option<Rect> {
        let (viewport, camera) = self.view.get()?;
        let rect = self
            .open
            .cards
            .get_untracked()
            .cards
            .get(card as usize)?
            .rect;
        Some(seen(viewport, camera, rect))
    }

    fn card_at(&self, at: Point) -> Option<u64> {
        let count = self.open.cards.get_untracked().cards.len() as u64;
        (0..count)
            .rev()
            .find(|c| self.place(*c).is_some_and(|r| r.contains(at)))
    }

    /// The card whose dot is there.
    fn dot_at(&self, at: Point) -> Option<u64> {
        let count = self.open.cards.get_untracked().cards.len() as u64;
        (0..count).rev().find(|c| {
            self.place(*c).is_some_and(|r| {
                let way = at - dot(r);
                way.x.hypot(way.y) < NEAR
            })
        })
    }

    fn arrow_at(&self, at: Point) -> Option<Arrow> {
        let cards = self.open.cards.get_untracked();
        let all = cards.arrows.iter().filter_map(|(arrow, _)| {
            let line = cards.line(*arrow, |c| self.place(c))?;
            Some((*arrow, distance(line, at)))
        });
        let near = all.filter(|(_, d)| *d < NEAR * 0.8);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(a, _)| a)
    }

    /// The place in the graph below a point of the window.
    fn world(&self, at: Point) -> Point {
        let view = self.view.get();
        view.map_or(Point::ZERO, |(viewport, camera)| camera.world(viewport, at))
    }

    /// Offers states to add there, wired to a card if there is one.
    fn offer(&self, cx: &mut EventCx<'_>, at: Point, from: Option<u64>) {
        let open = self.open;
        let place = self.world(at) - HALF;
        let item = move |name: &str, does: Does| {
            let wish = if does == Does::Nothing { "State" } else { name }.to_owned();
            MenuEntry::item(name, None, move |_| {
                add(open, &wish, does.clone(), place, from)
            })
        };
        let mut entries = Vec::new();
        if from.is_none() && open.copied.with(Option::is_some) {
            entries.push(MenuEntry::item("Paste", None, move |_| {
                paste(open, Some(place));
            }));
        }
        entries.push(item("Empty state", Does::Nothing).icon(icons::PLUS));
        let first = State {
            name: "First".into(),
            ..State::default()
        };
        let inner = Machine {
            states: vec![first],
            ..Machine::default()
        };
        let named = |name: &'static str, wish: &'static str, does: Does| {
            MenuEntry::item(name, None, move |_| {
                add(open, wish, does.clone(), place, from)
            })
        };
        let group = named("States inside of a state", "Group", Does::Inside(inner));
        entries.push(group.icon(icons::LIST));
        entries.push(named("Junction", "Junction", Does::Junction).icon(icons::GRAPH));
        entries.push(MenuEntry::separator());
        let motions = untrack(|| open.motion_names()).into_iter();
        entries.extend(motions.map(|m| item(&m, Does::Motion(m.clone())).icon(icons::PERSON)));
        let anchor = Rect::from_xywh(at.x, at.y, 1.0, 1.0);
        Dropdown::new(entries)
            .width(240.0)
            .searchable("Search movements", "There is no such movement")
            .open_at(cx, anchor);
    }

    /// What can be done with a state.
    fn card_menu(&self, cx: &mut EventCx<'_>, at: Point, card: u64) {
        let open = self.open;
        let mut entries = Vec::new();
        if let Some(state) = wires::state(card) {
            if state > 0 {
                let begin = move |_: &mut EventCx<'_>| begin_with(open, state);
                entries
                    .push(MenuEntry::item("Begin with this state", None, begin).icon(icons::MARK));
            }
            let kind = open
                .cards
                .with(|c| c.cards.get(card as usize).map(|c| c.kind));
            if kind == Some(Kind::Inside) {
                let go = move |_: &mut EventCx<'_>| {
                    open.go_to(open.place.get_untracked().inside(state));
                };
                entries.push(MenuEntry::item("Go inside", None, go).icon(icons::OPEN));
            }
            let nest = move |_: &mut EventCx<'_>| nest(open);
            entries
                .push(MenuEntry::item("Put inside of a new state", None, nest).icon(icons::LIST));
            let again = Arrow {
                from: Some(state),
                to: state,
            };
            let again = move |_: &mut EventCx<'_>| {
                open.edit_here("", |machine| wires::connect(machine, again));
                open.choose([state]);
            };
            entries.push(MenuEntry::item("Add a way to itself", None, again).icon(icons::TURN));
            let copy = move |_: &mut EventCx<'_>| duplicate(open);
            entries.push(MenuEntry::item("Duplicate", None, copy).icon(icons::DUPLICATE));
        }
        let remove = move |_: &mut EventCx<'_>| remove(open);
        entries.push(MenuEntry::item("Remove", None, remove).icon(icons::TRASH));
        Dropdown::new(entries).open_at(cx, Rect::from_xywh(at.x, at.y, 1.0, 1.0));
    }

    fn keys(&self, key: &Key, command: bool) -> bool {
        let open = self.open;
        match key {
            k if k.is(NamedKey::Delete) || k.is(NamedKey::Backspace) => remove(open),
            Key::Character(c) if command => match c.to_lowercase().as_str() {
                "d" => duplicate(open),
                "c" => copy(open),
                "x" => {
                    copy(open);
                    remove(open);
                }
                "v" => paste(open, None),
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// Where a rectangle of the graph is in the window.
fn seen(viewport: Rect, camera: Camera, rect: Rect) -> Rect {
    let at = camera.project(viewport, rect.min);
    let z = camera.zoom();
    Rect::from_xywh(at.x, at.y, rect.width() * z, rect.height() * z)
}

/// The dot at the edge of a card, from which ways are drawn.
fn dot(card: Rect) -> Point {
    Point::new(card.max.x, card.center().y)
}

fn distance([a, b]: [Point; 2], at: Point) -> f32 {
    let (way, to) = (b - a, at - a);
    let long = (way.x * way.x + way.y * way.y).max(1e-3);
    let t = ((way.x * to.x + way.y * to.y) / long).clamp(0.0, 1.0);
    let off = at - (a + way * t);
    off.x.hypot(off.y)
}

fn move_cards(open: Open, cards: &BTreeSet<u64>, by: Vec2) {
    open.edit_here("", |machine| {
        wires::settle(machine);
        let add = |at: &mut Option<[f32; 2]>| {
            if let Some([x, y]) = at {
                (*x, *y) = ((*x + by.x).round(), (*y + by.y).round());
            }
        };
        if cards.contains(&wires::EVERY) {
            let (every, _) = wires::places(machine);
            machine.at = Some([every.x, every.y]);
            add(&mut machine.at);
        }
        for state in states(cards) {
            if let Some(state) = machine.states.get_mut(state) {
                add(&mut state.at);
            }
        }
    });
}

fn states(cards: &BTreeSet<u64>) -> BTreeSet<usize> {
    cards.iter().filter_map(|c| wires::state(*c)).collect()
}

/// Makes a state the first one.
pub fn begin_with(open: Open, state: usize) {
    open.edit_here("", |machine| {
        wires::settle(machine);
        if state < machine.states.len() {
            let first = machine.states.remove(state);
            machine.states.insert(0, first);
        }
    });
    open.choose([0]);
}

/// Adds a state, with a way to it if it was drawn from a card.
fn add(open: Open, wish: &str, does: Does, at: Point, from: Option<u64>) {
    let mut new = 0;
    open.edit_here("", |machine| {
        wires::settle(machine);
        new = edit::add_state(machine, wish, does, [at.x.round(), at.y.round()]);
        if let Some(from) = from {
            let from = wires::state(from);
            wires::connect(machine, Arrow { from, to: new });
        }
    });
    open.choose([new]);
}

/// Puts the selected states inside of a new one.
fn nest(open: Open) {
    let which = states(&open.chosen.get_untracked());
    let mut done = Err("Select the states first");
    open.edit_here("", |machine| {
        wires::settle(machine);
        done = edit::nest(machine, &which);
    });
    match done {
        Ok(new) => open.choose([new]),
        Err(why) => open.desk.tell(why),
    }
}

fn remove(open: Open) {
    if let Some(arrow) = open.arrow.get_untracked() {
        open.edit_here("", |machine| edit::part(machine, arrow.from, arrow.to));
        return;
    }
    let cards = open.chosen.get_untracked();
    let gone = states(&cards);
    if gone.len() + 1 >= open.cards.with(|c| c.cards.len()) && !gone.is_empty() {
        open.desk.tell("There has to be a state here");
        return;
    }
    open.edit_here("", |machine| {
        wires::settle(machine);
        if cards.contains(&wires::EVERY) {
            machine.ways.retain(|w| !w.from.is_empty());
        }
        edit::remove_states(machine, &gone);
    });
    open.choose([]);
}

fn copy(open: Open) {
    let which = states(&open.chosen.get_untracked());
    if which.is_empty() {
        return;
    }
    let (graph, place) = (open.graph.get_untracked(), open.place.get_untracked());
    let Some(machine) = place.of(&graph) else {
        return;
    };
    let mut machine = machine.clone();
    wires::settle(&mut machine);
    let copied = edit::copied(&machine, &which);
    open.copied.set(Some(Rc::new(copied)));
}

fn duplicate(open: Open) {
    let before = open.copied.get_untracked();
    copy(open);
    paste(open, None);
    open.copied.set(before);
}

/// Adds what was copied, with its first card at a place, or beside the old ones.
fn paste(open: Open, at: Option<Point>) {
    let Some(what) = open.copied.get_untracked() else {
        return;
    };
    let first = what.states.first().and_then(|s| s.at);
    let by = match (at, first) {
        (Some(at), Some([x, y])) => [(at.x - x).round(), (at.y - y).round()],
        _ => [32.0, 32.0],
    };
    let mut new = Vec::new();
    open.edit_here("", |machine| {
        wires::settle(machine);
        new = edit::paste(machine, &what, by);
    });
    open.choose(new);
}

impl Widget for Board {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.canvas.measure(cx)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.canvas.paint(cx);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let open = self.open;
        if let Some((from, _)) = self.draws.get() {
            match event {
                Event::PointerMove { position } => {
                    self.draws.set(Some((from, *position)));
                    cx.set_cursor(CursorIcon::Crosshair);
                }
                Event::PointerUp { position, .. } => {
                    self.draws.set(None);
                    let inside = cx.rect().contains(*position);
                    match self.card_at(*position) {
                        Some(card) => {
                            let from_state = wires::state(from);
                            let to = wires::state(card).filter(|to| from_state != Some(*to));
                            if let Some(to) = to {
                                let arrow = Arrow {
                                    from: from_state,
                                    to,
                                };
                                open.edit_here("", |machine| wires::connect(machine, arrow));
                                open.choose([]);
                                open.arrow.set(Some(arrow));
                            }
                        }
                        None if inside => self.offer(cx, *position, Some(from)),
                        None => {}
                    }
                }
                Event::Key(k) if k.key.is(NamedKey::Escape) => self.draws.set(None),
                Event::FocusOut | Event::WindowFocusLost => self.draws.set(None),
                _ => return Propagation::Stop,
            }
            cx.request_paint();
            return Propagation::Stop;
        }
        match event {
            Event::PointerDown {
                position,
                button: PointerButton::Primary,
                clicks,
            } if !self.canvas.pan_mode() => {
                if let Some(card) = self.dot_at(*position) {
                    self.draws.set(Some((card, *position)));
                    cx.request_paint();
                    return Propagation::Stop;
                }
                let is_card = self.card_at(*position).is_some();
                let arrow = self.arrow_at(*position).filter(|_| !is_card);
                open.arrow.set_if_changed(arrow);
                if arrow.is_some() {
                    open.chosen.set_if_changed(BTreeSet::new());
                    return Propagation::Stop;
                }
                if *clicks == 2 {
                    let Some(card) = self.card_at(*position) else {
                        self.offer(cx, *position, None);
                        return Propagation::Stop;
                    };
                    let kind = open.cards.with(|c| c.cards[card as usize].kind);
                    if let Some(state) = wires::state(card).filter(|_| kind == Kind::Inside) {
                        open.go_to(open.place.get_untracked().inside(state));
                        return Propagation::Stop;
                    }
                }
            }
            Event::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } => {
                match self.card_at(*position) {
                    Some(card) => {
                        if !open.chosen.with(|c| c.contains(&card)) {
                            open.arrow.set_if_changed(None);
                            open.chosen.set([card].into());
                        }
                        self.card_menu(cx, *position, card);
                    }
                    None => self.offer(cx, *position, None),
                }
                return Propagation::Stop;
            }
            Event::PointerMove { position } if !self.canvas.dragging() => {
                let on_dot = self.dot_at(*position).is_some();
                let is_card = self.card_at(*position).is_some();
                let near = self.arrow_at(*position).filter(|_| !on_dot && !is_card);
                if self.near.replace(near) != near {
                    cx.request_paint();
                }
                let done = self.canvas.event(cx, event);
                if on_dot {
                    cx.set_cursor(CursorIcon::Crosshair);
                } else if near.is_some() {
                    cx.set_cursor(CursorIcon::Pointer);
                }
                return done;
            }
            Event::Key(k) if k.pressed && self.keys(&k.key, k.modifiers.command()) => {
                return Propagation::Stop;
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => {
                let is_free =
                    open.arrow.with(Option::is_none) && open.chosen.with(BTreeSet::is_empty);
                if is_free && open.go_out() {
                    return Propagation::Stop;
                }
                open.arrow.set_if_changed(None);
            }
            _ => {}
        }
        self.canvas.event(cx, event)
    }

    fn accepts_focus(&self) -> bool {
        true
    }

    fn role(&self) -> Role {
        Role::Canvas
    }

    fn label(&self) -> Option<String> {
        self.canvas.label()
    }

    fn access_items(&self, _: Rect, _: &ae_editor::astra::style::Styles) -> Vec<AccessItem> {
        let cards = self.open.cards.get_untracked();
        let item = |label: String, rect: Rect| AccessItem {
            role: Role::ListItem,
            label,
            rect,
            state: AccessState::default(),
            ..Default::default()
        };
        let states = (0u64..).zip(&cards.cards).filter_map(|(id, card)| {
            let mut rect = self.place(id)?;
            // Not where its dot is.
            rect.max.x -= NEAR;
            Some(item(card.title.clone(), rect))
        });
        let arrows = cards.arrows.iter().filter_map(|(arrow, _)| {
            let [a, b] = cards.line(*arrow, |c| self.place(c))?;
            let middle = a + (b - a) * 0.5;
            let name = |id: u64| &cards.cards[id as usize].title;
            let from = name(arrow.from.map_or(wires::EVERY, wires::card));
            let label = format!("{from} to {}", name(wires::card(arrow.to)));
            let rect = Rect::from_xywh(middle.x - 4.0, middle.y - 4.0, 8.0, 8.0);
            Some(item(label, rect))
        });
        states.chain(arrows).collect()
    }
}

struct Painter {
    open: Open,
    view: Rc<Cell<Option<(Rect, Camera)>>>,
    draws: Rc<Cell<Option<(u64, Point)>>>,
    near: Rc<Cell<Option<Arrow>>>,
    texts: Vec<[TextCache; 2]>,
    /// The state that ran last, and the way that was gone last, with its time.
    state: Option<usize>,
    gone: Option<(Arrow, Duration)>,
}

impl Painter {
    /// Finds the way that was gone since the last time.
    fn follow(&mut self, cards: &Cards, state: Option<usize>, now: Duration) {
        if state != self.state {
            if let (Some(from), Some(to)) = (self.state, state) {
                let is_there = |a: Arrow| cards.arrows.iter().any(|(b, _)| *b == a);
                let own = Arrow {
                    from: Some(from),
                    to,
                };
                let every = Arrow { from: None, to };
                let arrow = [own, every].into_iter().find(|a| is_there(*a));
                self.gone = arrow.map(|a| (a, now));
            }
            self.state = state;
        }
        if self
            .gone
            .is_some_and(|(_, when)| now.saturating_sub(when) > SHINES)
        {
            self.gone = None;
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>, cards: &Cards, frame: &Frame<'_>) {
        self.view.set(Some((frame.viewport, frame.camera)));
        let now = cx.elapsed();
        let place = self.open.place.get();
        let live = self.open.live.with(|l| {
            let part = l.parts.get(place.layer).copied().unwrap_or(0.0);
            let state = l.states.get(place.layer)?;
            let state = self
                .open
                .graph
                .with(|g| running(place.of(g)?, &place.path(g), state))?;
            Some((state, part))
        });
        let live = live.filter(|_| self.open.motion.with(Option::is_none));
        self.follow(cards, live.map(|l| l.0), now);
        let z = frame.camera.zoom();
        let place = |id: u64| Some(frame.rect(id, cards.cards.get(id as usize)?.rect));
        let chosen = self.open.arrow.get();
        let ink = kit::LABEL.mix(kit::TITLE, 0.25);
        for (arrow, count) in &cards.arrows {
            let Some(line) = cards.line(*arrow, place) else {
                continue;
            };
            let shines = self.gone.filter(|(a, _)| a == arrow).map(|(_, when)| {
                1.0 - now.saturating_sub(when).as_secs_f32() / SHINES.as_secs_f32()
            });
            // Those of a selected state are easier to see too.
            let ends = [
                arrow.from.map_or(wires::EVERY, wires::card),
                wires::card(arrow.to),
            ];
            let color = if chosen == Some(*arrow) {
                kit::EDGE
            } else if let Some(shines) = shines {
                ink.mix(kit::GO, shines.clamp(0.0, 1.0))
            } else if self.near.get() == Some(*arrow) {
                kit::TITLE
            } else if ends.iter().any(|e| frame.selected.contains(e)) {
                kit::SELECTED
            } else {
                ink
            };
            let wide = if chosen == Some(*arrow) || shines.is_some() {
                2.6
            } else {
                1.8
            };
            draw_arrow(cx.list(), line, wide * z.max(0.6), z, *count > 1, color);
        }
        if self.gone.is_some() {
            cx.request_animation();
        }
        self.texts.resize_with(cards.cards.len(), Default::default);
        for &i in frame.visible {
            let card = &cards.cards[i];
            let id = i as u64;
            let r = frame.rect(id, card.rect);
            let runs = live.filter(|(state, _)| wires::state(id) == Some(*state));
            let look = Look {
                is_first: id == 1,
                is_chosen: frame.selected.contains(&id),
                is_near: frame.hovered == Some(id),
                part: runs.map(|l| l.1),
            };
            draw_card(cx, r, z, card, &look, &mut self.texts[i]);
        }
        if let Some((from, to)) = self.draws.get()
            && let Some(card) = place(from)
        {
            draw_arrow(cx.list(), [dot(card), to], 2.2, z, false, kit::EDGE);
        }
    }
}

struct Look {
    is_first: bool,
    is_chosen: bool,
    is_near: bool,
    /// How much of its movement is done, if it runs.
    part: Option<f32>,
}

fn draw_card(
    cx: &mut PaintCx<'_>,
    r: Rect,
    z: f32,
    card: &Card,
    look: &Look,
    [name, more]: &mut [TextCache; 2],
) {
    let (title, does) = (&*card.title, &*card.does);
    let round = match card.kind {
        Kind::Junction => r.height() * 0.5,
        _ => 6.0 * z,
    };
    let ground = if look.is_near {
        kit::BAR.mix(kit::CANVAS, 0.5)
    } else {
        kit::BAR
    };
    let edge = if look.is_chosen {
        Border::new(2.0, kit::EDGE)
    } else if look.part.is_some() {
        Border::new(1.5, kit::GO)
    } else {
        Border::new(1.0, kit::WIRE)
    };
    if card.kind == Kind::Inside {
        // One behind the other, as there is more in it.
        for step in [2.0, 1.0] {
            let by = Vec2::new(step * 4.0 * z, step * 4.0 * z);
            let behind = Rect::from_xywh(r.x() + by.x, r.y() + by.y, r.width(), r.height());
            let edge = Border::new(1.0, kit::WIRE);
            cx.list()
                .rounded_rect(behind, round, kit::CANVAS, Some(edge));
        }
    }
    cx.list().rounded_rect(r, round, ground, Some(edge));
    let stripe = if matches!(card.kind, Kind::Every | Kind::Junction) {
        kit::CARE
    } else if look.is_first {
        kit::GO
    } else {
        kit::SELECTED
    };
    let side = Rect::from_xywh(
        r.x() + 6.0 * z,
        r.y() + 9.0 * z,
        3.0 * z,
        r.height() - 18.0 * z,
    );
    cx.list().fill_rounded_rect(side, 1.5 * z, stripe);
    if let Some(part) = look.part {
        let wide = (r.width() - 2.0 * round) * part.clamp(0.0, 1.0);
        let bar = Rect::from_xywh(r.x() + round, r.max.y - 5.0 * z, wide, 2.5 * z);
        cx.list().fill_rounded_rect(bar, 1.25 * z, kit::GO);
    }
    if z > 0.35 {
        let room = (r.width() - 32.0 * z).max(0.0);
        let left = r.x() + 16.0 * z;
        let mut write = |cache: &mut TextCache, text: &str, size: f32, middle: f32, ink: Color| {
            let text = cache.get_elided(cx.fonts(), text, &kit::text(size * z), room);
            let y = r.y() + middle * r.height() - text.size().height / 2.0;
            cx.list().text(Point::new(left, y), &text, ink);
        };
        if does.is_empty() {
            write(name, title, 0.92, 0.5, kit::TITLE);
        } else {
            write(name, title, 1.0, 0.33, kit::TITLE);
            write(more, does, 0.82, 0.68, kit::LABEL);
        }
    }
    let at = dot(r);
    let size = if look.is_near { 5.0 } else { 3.5 } * z.max(0.7);
    let spot = Rect::from_xywh(at.x - size, at.y - size, 2.0 * size, 2.0 * size);
    let ring = Border::new(1.5, if look.is_near { kit::EDGE } else { kit::WIRE });
    cx.list().rounded_rect(spot, size, kit::CARD, Some(ring));
}

/// A line with a head at its end, or with two if there are several ways.
fn draw_arrow(
    list: &mut DisplayList,
    [a, b]: [Point; 2],
    wide: f32,
    z: f32,
    two: bool,
    color: Color,
) {
    let way = b - a;
    let long = way.x.hypot(way.y);
    if long < 2.0 {
        return;
    }
    let ahead = way * (1.0 / long);
    let side = Vec2::new(-ahead.y, ahead.x);
    list.line(a, b, wide, color);
    let size = (9.0 * z).max(5.0);
    for nth in 0..=u8::from(two) {
        let tip = b - ahead * (f32::from(nth) * size * 0.9);
        let back = tip - ahead * size;
        let points = [
            back + side * (size * 0.55),
            tip,
            back - side * (size * 0.55),
        ];
        list.polyline(&points, wide, color);
    }
}
