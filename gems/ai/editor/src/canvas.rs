//! The states and ways as cards and arrows that can be drawn.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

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
use ae_gem_ai::mind::{Behaviour, State, Step, Task};

use crate::edit;
use crate::wires::{self, Arrow, Card, Cards, EVERY, LINE, TITLE, Wire};
use crate::work::Work;

/// Half of a card, to put it below the pointer with its middle.
const HALF: Vec2 = Vec2 { x: 92.0, y: 24.0 };
/// How near the pointer has to be to an arrow or a dot.
const NEAR: f32 = 8.0;
/// How long an arrow shines after its way was gone, in seconds of the game.
const SHINES: f32 = 0.7;

/// The graph of the file that is open.
pub fn canvas(work: Work) -> Element {
    Dynamic::new(
        move || work.open.path(),
        move |_| Element::new(Board::new(work)),
    )
    .into()
}

type Shared<T> = Rc<Cell<Option<T>>>;

struct Board {
    work: Work,
    canvas: Canvas<Cards>,
    /// What was painted last: where and how.
    view: Shared<(Rect, Camera)>,
    /// A way that is drawn: its first card, and where the pointer is.
    draws: Shared<(u64, Point)>,
    /// The arrow under the pointer.
    near: Shared<Arrow>,
}

impl Board {
    fn new(work: Work) -> Self {
        let (view, draws, near) = <(Shared<_>, Shared<_>, Shared<_>)>::default();
        let mut painter = Painter {
            work,
            view: Rc::clone(&view),
            draws: Rc::clone(&draws),
            near: Rc::clone(&near),
            texts: Vec::new(),
            words: Vec::new(),
        };
        let canvas = Canvas::new(
            work.cards,
            signal(None),
            work.chosen,
            move |cx, cards, frame| painter.paint(cx, cards, frame),
        );
        let canvas = canvas
            .on_move(move |cards, by| move_cards(work, cards, by))
            .named("States");
        Self {
            work,
            canvas,
            view,
            draws,
            near,
        }
    }

    /// Where a card is in the window.
    fn place(&self, id: u64) -> Option<Rect> {
        let (viewport, camera) = self.view.get()?;
        let rect = self.work.cards.get_untracked().card(id)?.rect;
        Some(seen(viewport, camera, rect))
    }

    /// The topmost card for which something is so.
    fn top(&self, is: impl Fn(Rect) -> bool) -> Option<u64> {
        let (viewport, camera) = self.view.get()?;
        let cards = self.work.cards.get_untracked();
        let mut all = cards.cards.iter().rev();
        all.find(|c| is(seen(viewport, camera, c.rect)))
            .map(|c| c.id)
    }

    fn card_at(&self, at: Point) -> Option<u64> {
        self.top(|r| r.contains(at))
    }

    /// The card whose dot is there.
    fn dot_at(&self, at: Point) -> Option<u64> {
        let zoom = self.view.get()?.1.zoom();
        self.top(|r| {
            let way = at - dot(r, zoom);
            way.x.hypot(way.y) < NEAR
        })
    }

    fn arrow_at(&self, at: Point) -> Option<Arrow> {
        let zoom = self.view.get()?.1.zoom();
        let cards = self.work.cards.get_untracked();
        let all = cards.wires.iter().filter_map(|wire| {
            let line = cards.line(wire.arrow, zoom, |c| self.place(c))?;
            let far = line.windows(2).map(|l| distance([l[0], l[1]], at));
            Some((wire.arrow, far.fold(f32::INFINITY, f32::min)))
        });
        let near = all.filter(|(_, d)| *d < NEAR * 0.8);
        near.min_by(|a, b| a.1.total_cmp(&b.1)).map(|(a, _)| a)
    }

    /// Whether only a box is there, in which there is still room.
    fn is_ground(&self, at: Point, id: u64) -> bool {
        let Some((_, camera)) = self.view.get() else {
            return false;
        };
        let cards = self.work.cards.get_untracked();
        let title = cards.card(id).filter(|c| c.is_box).map(head_high);
        let place = self.place(id).zip(title);
        place.is_some_and(|(r, high)| at.y > r.y() + high * camera.zoom())
    }

    /// The place in the graph below a point of the window.
    fn world(&self, at: Point) -> Point {
        let view = self.view.get();
        view.map_or(Point::ZERO, |(viewport, camera)| camera.world(viewport, at))
    }

    /// Offers states to add there, wired to a card if there is one.
    fn offer(&self, cx: &mut EventCx<'_>, at: Point, from: Option<u64>, outer: Option<usize>) {
        let work = self.work;
        let place = self.world(at) - HALF;
        let item = move |name: &str, what: &str| {
            let new = State {
                name: capital(name),
                does: match what {
                    "" => Vec::new(),
                    what => vec![task(work, what)],
                },
                ..State::default()
            };
            MenuEntry::item(capital(name), None, move |_| {
                add(work, new.clone(), place, from, outer);
            })
        };
        let mut entries = Vec::new();
        if from.is_none() && work.copied.with(Option::is_some) {
            entries.push(MenuEntry::item("Paste", None, move |_| {
                paste(work, Some(place), outer);
            }));
        }
        entries.push(item("State", "").icon(icons::PLUS));
        entries.extend(tasks(work, |name, about| item(name, name).detail(about)));
        Dropdown::new(entries)
            .width(380.0)
            .searchable("Search tasks", "There is no such task")
            .open_at(cx, Rect::from_xywh(at.x, at.y, 1.0, 1.0));
    }

    /// What can be done with a state.
    fn card_menu(&self, cx: &mut EventCx<'_>, at: Point, card: u64) {
        let work = self.work;
        let mut entries = Vec::new();
        if let Some(state) = wires::state(card) {
            let place = self.world(at) - HALF;
            let inside = move |_: &mut EventCx<'_>| {
                let new = State {
                    name: "State".into(),
                    ..State::default()
                };
                add(work, new, place, None, Some(state));
            };
            entries.push(MenuEntry::item("Add a state inside", None, inside).icon(icons::PLUS));
            let begin = move |_: &mut EventCx<'_>| {
                let mut first = state;
                work.edit("", |it| {
                    wires::settle(it);
                    first = edit::begin_with(it, state);
                });
                work.choose([first]);
            };
            entries.push(MenuEntry::item("Begin with this state", None, begin).icon(icons::MARK));
            let again = Arrow {
                from: Some(state),
                to: state,
            };
            let again = move |_: &mut EventCx<'_>| {
                work.edit("", |it| edit::connect(it, again));
                work.choose([state]);
            };
            entries.push(MenuEntry::item("Add a way to itself", None, again).icon(icons::TURN));
            let copy = move |_: &mut EventCx<'_>| duplicate(work);
            entries.push(MenuEntry::item("Duplicate", None, copy).icon(icons::DUPLICATE));
            let name = untrack(|| work.with(|it| it.states.get(state).map(|s| s.name.clone())));
            if let Some(name) = name.filter(|_| untrack(|| work.desk.is_playing())) {
                let go = move |_: &mut EventCx<'_>| send(work, &name);
                entries.push(MenuEntry::item("Go there in the game", None, go).icon(icons::PLAY));
            }
        }
        let remove = move |_: &mut EventCx<'_>| remove(work);
        entries.push(MenuEntry::item("Remove", None, remove).icon(icons::TRASH));
        Dropdown::new(entries).open_at(cx, Rect::from_xywh(at.x, at.y, 1.0, 1.0));
    }

    fn keys(&self, key: &Key, command: bool) -> bool {
        let work = self.work;
        match key {
            k if k.is(NamedKey::Delete) || k.is(NamedKey::Backspace) => remove(work),
            Key::Character(c) if command => match c.to_lowercase().as_str() {
                "d" => duplicate(work),
                "c" => copy(work),
                "x" => {
                    copy(work);
                    remove(work);
                }
                "v" => paste(work, None, None),
                _ => return false,
            },
            _ => return false,
        }
        true
    }
}

/// A name with a large letter at its beginning.
fn capital(name: &str) -> String {
    let mut all = name.chars();
    let first = all.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + all.as_str()
}

/// An entry of a menu for each kind of task, below the names of their groups.
pub fn tasks(work: Work, item: impl Fn(&str, &'static str) -> MenuEntry) -> Vec<MenuEntry> {
    let can = work.can.get_untracked();
    let mut groups: Vec<&str> = Vec::new();
    for task in can.tasks() {
        if !groups.contains(&task.group) {
            groups.push(task.group);
        }
    }
    let mut entries = Vec::new();
    for group in groups {
        entries.push(MenuEntry::heading(group));
        let own = can.tasks().iter().filter(|t| t.group == group);
        entries.extend(own.map(|t| item(t.name, t.about)));
    }
    entries
}

/// A new task. What it changes is the first value, if there is one.
pub fn task(work: Work, what: &str) -> Task {
    let mut new = Task {
        what: what.into(),
        ..Task::default()
    };
    let can = work.can.get_untracked();
    let settings = can.task(what).map_or(&[][..], |kind| kind.settings);
    let value = untrack(|| work.with(|it| it.values.first().map(|v| v.name.clone())));
    for setting in settings {
        if setting.takes == ae_gem_ai::mind::Takes::Value
            && let Some(value) = &value
        {
            let value = ae_gem_ai::mind::Set::Text(value.clone());
            new.set.insert(setting.key.into(), value);
        }
    }
    new
}

/// Sends the one who is shown to a state.
fn send(work: Work, state: &str) {
    let who = untrack(|| work.live.with(|l| l.who.as_ref().map(|w| w.0)));
    let sent = who.and_then(|who| {
        work.desk.game(|world| {
            let brain = world.get_mut::<ae_gem_ai::mind::Brain>(who);
            brain.is_some_and(|mut brain| brain.go(state))
        })
    });
    if sent != Some(true) {
        work.desk.tell("Nobody in the game follows this behaviour");
    }
}

/// How high the part of a box with its name and its tasks is.
fn head_high(card: &Card) -> f32 {
    TITLE + card.lines.len() as f32 * LINE
}

/// Where a rectangle of the graph is in the window.
fn seen(viewport: Rect, camera: Camera, rect: Rect) -> Rect {
    let at = camera.project(viewport, rect.min);
    let z = camera.zoom();
    Rect::from_xywh(at.x, at.y, rect.width() * z, rect.height() * z)
}

/// The dot at the edge of a card, from which ways are drawn.
fn dot(card: Rect, zoom: f32) -> Point {
    Point::new(card.max.x, card.y() + TITLE * 0.5 * zoom)
}

fn distance([a, b]: [Point; 2], at: Point) -> f32 {
    let (way, to) = (b - a, at - a);
    let long = (way.x * way.x + way.y * way.y).max(1e-3);
    let t = ((way.x * to.x + way.y * to.y) / long).clamp(0.0, 1.0);
    let off = at - (a + way * t);
    off.x.hypot(off.y)
}

fn move_cards(work: Work, cards: &BTreeSet<u64>, by: Vec2) {
    work.edit("", |it| {
        wires::settle(it);
        let add = |at: &mut Option<[f32; 2]>| {
            if let Some([x, y]) = at {
                (*x, *y) = ((*x + by.x).round(), (*y + by.y).round());
            }
        };
        if cards.contains(&EVERY) {
            let at = Cards::new(it).cards[0].rect.min;
            it.at = Some([at.x, at.y]);
            add(&mut it.at);
        }
        let chosen = states(cards);
        for state in &chosen {
            // It goes along with the box around it.
            let is_along = wires::around(it, *state).iter().any(|s| chosen.contains(s));
            if let Some(state) = it.states.get_mut(*state).filter(|_| !is_along) {
                add(&mut state.at);
            }
        }
    });
}

fn states(cards: &BTreeSet<u64>) -> BTreeSet<usize> {
    cards.iter().filter_map(|c| wires::state(*c)).collect()
}

/// Where a place of the graph is, seen from a state.
fn from_state(it: &Behaviour, at: Point, outer: Option<usize>) -> [f32; 2] {
    let base = outer.map_or(Point::ZERO, |o| wires::place(it, o));
    [(at.x - base.x).round(), (at.y - base.y).round()]
}

/// Adds a state, with a way to it if it was drawn from a card.
fn add(work: Work, state: State, at: Point, from: Option<u64>, outer: Option<usize>) {
    let mut new = 0;
    work.edit("", |it| {
        wires::settle(it);
        let at = from_state(it, at, outer);
        new = edit::add_state(it, state, outer, at);
        if let Some(from) = from {
            let from = wires::state(from);
            edit::connect(it, Arrow { from, to: new });
        }
    });
    work.choose([new]);
}

/// Removes what is selected.
pub fn remove(work: Work) {
    if let Some(arrow) = work.arrow.get_untracked() {
        work.arrow.set(None);
        work.edit("", |it| edit::cut_all(it, arrow));
        return;
    }
    let cards = work.chosen.get_untracked();
    let gone = states(&cards);
    let is_all = untrack(|| work.with(|it| edit::with_inner(it, &gone).len() == it.states.len()));
    if is_all {
        work.desk.tell("A behaviour needs a state");
        return;
    }
    work.choose([]);
    work.edit("", |it| {
        wires::settle(it);
        if cards.contains(&EVERY) {
            it.ways.retain(|w| !w.from.is_empty());
        }
        edit::remove_states(it, &gone);
    });
}

fn copy(work: Work) {
    let which = states(&work.chosen.get_untracked());
    if which.is_empty() {
        return;
    }
    let what = untrack(|| {
        work.with(|it| {
            let mut it = it.clone();
            wires::settle(&mut it);
            edit::copied(&it, &which)
        })
    });
    work.copied.set(Some(Rc::new(what)));
}

/// Adds what is selected once more.
pub fn duplicate(work: Work) {
    let before = work.copied.get_untracked();
    let first = states(&work.chosen.get_untracked()).first().copied();
    let outer = first.and_then(|s| {
        untrack(|| work.with(|it| wires::around(it, s)))
            .first()
            .copied()
    });
    copy(work);
    paste(work, None, outer);
    work.copied.set(before);
}

/// Adds what was copied, with its first card at a place, or beside the old ones.
fn paste(work: Work, at: Option<Point>, outer: Option<usize>) {
    let Some(what) = work.copied.get_untracked() else {
        return;
    };
    let first = what.states.iter().find(|s| s.inside.is_empty());
    let first = first.and_then(|s| s.at);
    let mut new = Vec::new();
    work.edit("", |it| {
        wires::settle(it);
        let by = match (at, first) {
            (Some(at), Some([x, y])) => {
                let [to_x, to_y] = from_state(it, at, outer);
                [to_x - x, to_y - y]
            }
            _ => [36.0, 36.0],
        };
        new = edit::paste(it, &what, outer, by);
    });
    work.choose(new);
}

impl Widget for Board {
    fn measure(&mut self, cx: &mut MeasureCx<'_>) -> SizeHint {
        self.canvas.measure(cx)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.canvas.paint(cx);
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let work = self.work;
        if let Some((from, _)) = self.draws.get() {
            match event {
                Event::PointerMove { position } => {
                    self.draws.set(Some((from, *position)));
                    cx.set_cursor(CursorIcon::Crosshair);
                }
                Event::PointerUp { position, .. } => {
                    self.draws.set(None);
                    let is_inside = cx.rect().contains(*position);
                    let card = self.card_at(*position);
                    let own = card.filter(|c| !self.is_ground(*position, *c));
                    if let Some(to) = own.filter(|c| *c != from).and_then(wires::state) {
                        let from = wires::state(from);
                        let arrow = Arrow { from, to };
                        work.edit("", |it| edit::connect(it, arrow));
                        work.choose([]);
                        work.arrow.set(Some(arrow));
                    } else if own.is_none() && is_inside {
                        self.offer(cx, *position, Some(from), card.and_then(wires::state));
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
                let card = self.card_at(*position);
                let is_free = card.is_none_or(|c| self.is_ground(*position, c));
                let arrow = self.arrow_at(*position).filter(|_| is_free);
                work.arrow.set_if_changed(arrow);
                if arrow.is_some() {
                    work.chosen.set_if_changed(BTreeSet::new());
                    return Propagation::Stop;
                }
                if *clicks == 2 && is_free {
                    self.offer(cx, *position, None, card.and_then(wires::state));
                    return Propagation::Stop;
                }
                // The file inside of a state opens like a folder.
                let state = card.and_then(wires::state).filter(|_| *clicks == 2);
                let file = state.and_then(|s| {
                    let file = untrack(|| work.with(|it| it.states.get(s).map(|s| s.file.clone())));
                    file.filter(|f| !f.is_empty())
                });
                if let Some(file) = file {
                    work.desk.open(Some(&file));
                    return Propagation::Stop;
                }
            }
            Event::PointerDown {
                position,
                button: PointerButton::Secondary,
                ..
            } => {
                let card = self.card_at(*position);
                match card.filter(|c| !self.is_ground(*position, *c)) {
                    Some(card) => {
                        if !work.chosen.get_untracked().contains(&card) {
                            work.arrow.set_if_changed(None);
                            work.chosen.set([card].into());
                        }
                        self.card_menu(cx, *position, card);
                    }
                    None => self.offer(cx, *position, None, card.and_then(wires::state)),
                }
                return Propagation::Stop;
            }
            Event::PointerMove { position } if !self.canvas.dragging() => {
                let on_dot = self.dot_at(*position).is_some();
                let card = self.card_at(*position);
                let is_free = card.is_none_or(|c| self.is_ground(*position, c));
                let near = self.arrow_at(*position).filter(|_| !on_dot && is_free);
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
                work.arrow.set_if_changed(None);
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
        let Some((viewport, camera)) = self.view.get() else {
            return Vec::new();
        };
        let cards = self.work.cards.get_untracked();
        let item = |label: String, rect: Rect| AccessItem {
            role: Role::ListItem,
            label,
            rect,
            state: AccessState::default(),
            ..Default::default()
        };
        let z = camera.zoom();
        let states = cards.cards.iter().map(|card| {
            let mut rect = seen(viewport, camera, card.rect);
            // Not where its dot is, and for a box only its name.
            rect.max.x -= 2.0 * NEAR;
            rect.max.y = rect.max.y.min(rect.y() + TITLE * z);
            item(card.title.clone(), rect)
        });
        let arrows = cards.wires.iter().filter_map(|wire| {
            let line = cards.line(wire.arrow, z, |c| self.place(c))?;
            let middle = cards.words_at(wire.arrow, &line);
            let name = |id: u64| cards.card(id).map(|c| &*c.title);
            let from = name(wire.arrow.from.map_or(EVERY, wires::card))?;
            let label = format!("{from} to {}", name(wires::card(wire.arrow.to))?);
            let rect = Rect::from_xywh(middle.x - 4.0, middle.y - 4.0, 8.0, 8.0);
            Some(item(label, rect))
        });
        states.chain(arrows).collect()
    }
}

struct Painter {
    work: Work,
    view: Shared<(Rect, Camera)>,
    draws: Shared<(u64, Point)>,
    near: Shared<Arrow>,
    texts: Vec<Vec<TextCache>>,
    words: Vec<TextCache>,
}

/// How much an arrow shines, as one of its ways was just gone.
fn shines(it: &Behaviour, wire: &Wire, trail: &[Step]) -> f32 {
    let is_own = |step: &&Step| {
        step.way.is_some_and(|w| wire.ways.contains(&w))
            && wire.arrow.from.is_none_or(|from| {
                let state = step.from.as_ref().and_then(|s| wires::find(it, s));
                state.is_some_and(|s| s == from || wires::around(it, s).contains(&from))
            })
    };
    let last = trail.iter().rev().find(is_own);
    last.map_or(0.0, |step| (1.0 - step.ago / SHINES).clamp(0.0, 1.0))
}

impl Painter {
    fn paint(&mut self, cx: &mut PaintCx<'_>, cards: &Cards, frame: &Frame<'_>) {
        self.view.set(Some((frame.viewport, frame.camera)));
        let z = frame.camera.zoom();
        // What is in a box that is dragged goes along with it.
        let rect = |card: &Card| {
            let ids = [card.id].into_iter().chain(card.around.iter().copied());
            let holds = ids.into_iter().find(|id| frame.selected.contains(id));
            frame.rect(holds.unwrap_or(card.id), card.rect)
        };
        let place = |id: u64| cards.card(id).map(rect);
        let live = self.work.live.get();
        let counts = self.work.crowd.get();
        self.texts.resize_with(cards.cards.len(), Default::default);
        self.words.resize_with(cards.wires.len(), Default::default);
        let look = |card: &Card| {
            let part = live.path.iter().find(|(name, _)| *name == card.title);
            Look {
                is_chosen: frame.selected.contains(&card.id),
                is_near: frame.hovered == Some(card.id),
                seconds: part.map(|(_, seconds)| *seconds),
                // With only one there is nothing to count.
                count: (counts.count > 1)
                    .then(|| counts.states.get(&card.title).copied())
                    .flatten(),
            }
        };
        let (boxes, single): (Vec<usize>, Vec<usize>) =
            frame.visible.iter().partition(|i| cards.cards[**i].is_box);
        for i in boxes {
            let card = &cards.cards[i];
            draw_card(cx, rect(card), z, card, &look(card), &mut self.texts[i]);
        }
        let chosen = self.work.arrow.get();
        let doc = self.work.open.get();
        let ink = kit::LABEL.mix(kit::TITLE, 0.25);
        for (wire, text) in cards.wires.iter().zip(&mut self.words) {
            let arrow = wire.arrow;
            let Some(line) = cards.line(arrow, z, place) else {
                continue;
            };
            let shines = shines(&doc.0, wire, &live.trail);
            // Those of a selected state are easier to see too.
            let ends = [arrow.from.map_or(EVERY, wires::card), wires::card(arrow.to)];
            let is_chosen = chosen == Some(arrow);
            let color = if is_chosen {
                kit::EDGE
            } else if shines > 0.0 {
                ink.mix(kit::GO, shines)
            } else if self.near.get() == Some(arrow) {
                kit::TITLE
            } else if ends.iter().any(|e| frame.selected.contains(e)) {
                kit::SELECTED
            } else {
                ink
            };
            let wide = if is_chosen || shines > 0.0 { 2.6 } else { 1.8 };
            draw_arrow(
                cx.list(),
                &line,
                wide * z.max(0.6),
                z,
                wire.ways.len() > 1,
                color,
            );
            if z > 0.5 {
                draw_words(cx, text, wire, cards.words_at(arrow, &line), z, color);
            }
        }
        for i in single {
            let card = &cards.cards[i];
            draw_card(cx, rect(card), z, card, &look(card), &mut self.texts[i]);
        }
        if let Some((from, to)) = self.draws.get()
            && let Some(card) = place(from)
        {
            draw_arrow(cx.list(), &[dot(card, z), to], 2.2, z, false, kit::EDGE);
        }
    }
}

struct Look {
    is_chosen: bool,
    is_near: bool,
    /// For how long the one who is shown has been in it.
    seconds: Option<f32>,
    /// How many are in it.
    count: Option<usize>,
}

/// When a way is gone, on its arrow.
fn draw_words(
    cx: &mut PaintCx<'_>,
    cache: &mut TextCache,
    wire: &Wire,
    at: Point,
    z: f32,
    color: Color,
) {
    let words = match wire.ways.len() {
        1 => wire.words.clone(),
        count => format!("{}  +{}", wire.words, count - 1),
    };
    let text = cache.get_elided(cx.fonts(), &words, &kit::text(0.78 * z), 150.0 * z);
    let size = text.size();
    let left = Point::new(at.x - size.width / 2.0, at.y - size.height / 2.0);
    let (x, y) = (5.0 * z, 1.5 * z);
    let ground = Rect::from_xywh(
        left.x - x,
        left.y - y,
        size.width + 2.0 * x,
        size.height + 2.0 * y,
    );
    cx.list().fill_rounded_rect(ground, 4.0 * z, kit::CANVAS);
    cx.list().text(left, &text, color);
}

fn draw_card(
    cx: &mut PaintCx<'_>,
    r: Rect,
    z: f32,
    card: &Card,
    look: &Look,
    texts: &mut Vec<TextCache>,
) {
    let round = 6.0 * z;
    let ground = if card.is_box {
        kit::BAR.mix(kit::CANVAS, 0.62)
    } else if look.is_near {
        kit::BAR.mix(kit::CANVAS, 0.5)
    } else {
        kit::BAR
    };
    let edge = if look.is_chosen {
        Border::new(2.0, kit::EDGE)
    } else if look.seconds.is_some() {
        Border::new(2.0, kit::GO)
    } else {
        Border::new(1.0, kit::WIRE)
    };
    cx.list().rounded_rect(r, round, ground, Some(edge));
    let stripe = if card.id == EVERY {
        kit::CARE
    } else if card.is_first {
        kit::GO
    } else {
        kit::SELECTED
    };
    let side = Rect::from_xywh(
        r.x() + 7.0 * z,
        r.y() + 9.0 * z,
        3.0 * z,
        (TITLE - 18.0) * z,
    );
    cx.list().fill_rounded_rect(side, 1.5 * z, stripe);
    if z > 0.3 {
        texts.resize_with(card.lines.len() + 2, Default::default);
        let middle = r.y() + TITLE * 0.5 * z;
        let right = match (look.seconds, look.count) {
            (Some(seconds), None) => format!("{seconds:.1} s"),
            (Some(seconds), Some(count)) => format!("{seconds:.1} s  \u{00d7}{count}"),
            (None, Some(count)) => format!("\u{00d7}{count}"),
            (None, None) => card.hint.to_owned(),
        };
        let is_live = look.seconds.is_some() || look.count.is_some();
        let (names, lines) = texts.split_at_mut(2);
        let mut end = r.max.x - 14.0 * z;
        if !right.is_empty() {
            let ink = if is_live { kit::GO } else { kit::LABEL };
            let text = names[1].get_elided(cx.fonts(), &right, &kit::text(0.78 * z), 90.0 * z);
            end -= text.size().width;
            let y = middle - text.size().height / 2.0;
            cx.list().text(Point::new(end, y), &text, ink);
            end -= 6.0 * z;
        }
        let mut write = |cache: &mut TextCache, text: &str, size: f32, y: f32, end: f32, ink| {
            let left = r.x() + 17.0 * z;
            let style = kit::text(size * z);
            let text = cache.get_elided(cx.fonts(), text, &style, (end - left).max(0.0));
            let y = y - text.size().height / 2.0;
            cx.list().text(Point::new(left, y), &text, ink);
        };
        write(&mut names[0], &card.title, 1.0, middle, end, kit::TITLE);
        for (i, (line, cache)) in card.lines.iter().zip(lines).enumerate() {
            let y = r.y() + (TITLE - 2.0 + (i as f32 + 0.5) * LINE) * z;
            write(cache, line, 0.82, y, r.max.x - 10.0 * z, kit::LABEL);
        }
    }
    let at = dot(r, z);
    let size = if look.is_near { 5.0 } else { 3.5 } * z.max(0.7);
    let spot = Rect::from_xywh(at.x - size, at.y - size, 2.0 * size, 2.0 * size);
    let ring = Border::new(1.5, if look.is_near { kit::EDGE } else { kit::WIRE });
    cx.list().rounded_rect(spot, size, kit::CARD, Some(ring));
}

/// A line with a head at its end, or with two if there are several ways.
fn draw_arrow(
    list: &mut DisplayList,
    line: &[Point],
    wide: f32,
    z: f32,
    is_double: bool,
    color: Color,
) {
    let [.., a, b] = *line else { return };
    let way = b - a;
    let long = way.x.hypot(way.y);
    if long < 2.0 {
        return;
    }
    let ahead = way * (1.0 / long);
    let side = Vec2::new(-ahead.y, ahead.x);
    list.polyline(line, wide, color);
    let size = (9.0 * z).max(5.0);
    for nth in 0..=u8::from(is_double) {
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
