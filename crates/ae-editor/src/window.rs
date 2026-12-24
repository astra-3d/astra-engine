//! Everything in the window, with the keys that work everywhere, and what keeps going: the
//! game, and looking for new files and messages.

use crate::bars;
use crate::build::State;
use crate::dock::{self, DockView, Pane};
use crate::document::{Document, Tool};
use crate::look;
use crate::panel::Home;
use crate::parts::changing;
use crate::relay::{self, Order};
use crate::stage::Running;
use crate::{console, files, gems, hierarchy, inspector, log, project, view};
use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, untrack};
use astra::ui::{ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget};
use astra::widgets::{Dropdown, Flex, TextCache};
use astra::{Key, NamedKey, Rect, WindowAction};
use astra_engine_client::platform::Pace;
use astra_engine_client::render::Shows;
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// How often it looks for what has changed outside.
const LOOK: Duration = Duration::from_millis(250);

/// Turns the lines that scripts draw on and off, for the scene and the game.
fn sketches(document: Document) -> Element {
    let sketch = document.sight.sketch;
    changing(
        move || (look::SKETCH, sketch.get()),
        "Lines that scripts draw",
        move |_| sketch.update(|v| *v = !*v),
    )
}

/// Selecting, and what gems bring along to do in the scene. Without any, nothing is chosen.
fn modes(document: Document) -> Vec<Element> {
    let layout = document.layout;
    let sight = document.sight;
    let own = layout.own(Home::Mode);
    if own.is_empty() {
        return vec![];
    }
    let select = changing(
        move || (look::POINTER, sight.mode.get().is_none()),
        "Select and move",
        move |_| sight.leave(),
    );
    let own = own.into_iter().map(|pane| {
        let icon = layout.icon(pane);
        let is_on = move || (icon, sight.mode.get() == Some(pane.name()));
        changing(is_on, pane.name(), move |_| layout.show(pane))
    });
    std::iter::once(select).chain(own).collect()
}

pub fn root(document: Document, relay: Option<Relay>) -> Element {
    let is_over = relay.as_ref().map(|r| r.is_over);
    let panes = DockView::element(
        document,
        move |pane| match pane {
            Pane::Hierarchy => hierarchy::hierarchy(document),
            Pane::Scene => view::scene_with_modes(document),
            Pane::Game => view::game(document),
            Pane::Inspector => inspector::inspector(document),
            Pane::Project => project::project(document),
            Pane::Console => console::console(document),
            Pane::Gems => gems::gems(document),
            Pane::Controls => crate::controls::controls(document),
            Pane::Own(name) => {
                let body = document.layout.body(document, name);
                body.unwrap_or_else(|| Flex::row().with([]))
            }
        },
        move |pane| match pane {
            Pane::Scene => {
                let sight = document.sight;
                let fit =
                    crate::parts::button(look::FIT, "Show what is selected  ·  F", move |_| {
                        document.focus();
                    });
                let grid = changing(
                    move || (look::GRID, sight.grid.get()),
                    "Grid",
                    move |_| sight.grid.update(|v| *v = !*v),
                );
                let signs = changing(
                    move || (look::SIGNS, sight.signs.get()),
                    "Icons",
                    move |_| sight.signs.update(|v| *v = !*v),
                );
                let views = changing(
                    move || {
                        let is_other = sight.shows.get() != Shows::Light;
                        (look::VIEWS, is_other || sight.numbers.get())
                    },
                    "What the picture shows",
                    move |cx| Dropdown::new(untrack(|| bars::views(document))).open(cx),
                );
                let modes = modes(document);
                let rest = [views, sketches(document), signs, grid, fit];
                modes.into_iter().chain(rest).collect()
            }
            Pane::Game => vec![sketches(document)],
            _ => vec![],
        },
    );
    let window = Window {
        document,
        time: None,
        pace: Pace::default(),
        beats: 0,
        written: untrack(|| document.layout.kept()),
        relay,
    };
    let over = Overlay {
        document,
        is_over,
        text: TextCache::default(),
    };
    Element::new(window).children([
        bars::title_bar(document),
        bars::tools(document),
        panes,
        bars::status(document),
        Element::new(over),
    ])
}

struct Window {
    document: Document,
    /// When the game went on last.
    time: Option<Duration>,
    /// The clock alone would make things tremble.
    pace: Pace,
    beats: u32,
    /// The layout as it is on the disk.
    written: dock::Kept,
    relay: Option<Relay>,
}
/// Changing over to the next editor.
pub struct Relay {
    pub orders: Receiver<Order>,
    /// The next one has been asked for, and this one only waits.
    pub is_over: Signal<bool>,
    /// The beat at which it was asked for.
    pub since: u32,
}
/// Beats until the next editor should have a window: half a minute.
const PATIENCE: u32 = 120;
impl Window {
    /// Lets the next editor take over when there are new scripts and nobody is in the middle
    /// of something.
    fn relay(&mut self, cx: &mut EventCx<'_>) {
        let document = self.document;
        let (Some(relay), Some(builder)) = (&mut self.relay, document.builder()) else {
            return;
        };
        if self.beats == 1 {
            relay::here();
        }
        match relay.orders.try_recv() {
            Ok(Order::Close) => return cx.window_action(WindowAction::Close),
            Ok(Order::GoOn(why)) => {
                relay.is_over.set(false);
                builder.refuse();
                if let Some(keeper) = document.keeper() {
                    keeper.take_back();
                    document.keep(keeper);
                }
                let text = "The game does not start with the new scripts, so the old ones go on.";
                log::say(log::Level::ERROR, "editor", format!("{text} {why}"));
                document.layout.show(Pane::Console);
                document.tell(text);
            }
            Err(_) => {}
        }
        if relay.is_over.get_untracked() {
            if self.beats.wrapping_sub(relay.since) == PATIENCE {
                relay::enough();
            }
            return;
        }
        let state = builder.state();
        document.scripts.set_if_changed(state.clone());
        let waits = document.waits.get_untracked();
        match state {
            State::Current if waits => {
                document.waits.set(false);
                document.start();
            }
            State::Wrong if waits => {
                document.waits.set(false);
                document.layout.show(Pane::Console);
                document.tell("The scripts have mistakes. The console says where.");
            }
            State::Ready(program) => {
                let place = cx.window_place();
                let is_free = document.running.get_untracked() == Running::No
                    && !cx.is_covered()
                    && !cx.is_pointer_captured();
                // While somebody writes code, no window jumps in front of it.
                if !is_free || !place.is_some_and(|p| p.focused) {
                    return;
                }
                if let Some(keeper) = document.keeper() {
                    keeper.keep_layout(&untrack(|| document.layout.kept()));
                    keeper.give_away();
                }
                cx.set_focus(None);
                match relay::State::of(document, place, waits).hand_over(&program) {
                    Ok(()) => {
                        relay.is_over.set(true);
                        relay.since = self.beats;
                        document.waits.set(false);
                        document.tell("Taking over the new scripts…");
                    }
                    Err(e) => {
                        builder.refuse();
                        if let Some(keeper) = document.keeper() {
                            keeper.take_back();
                            document.keep(keeper);
                        }
                        document.tell(format!("The new scripts cannot be taken over: {e}"));
                    }
                }
            }
            _ => {}
        }
    }
    fn look(&mut self) {
        let document = self.document;
        let files = document.files.get_untracked().round();
        if document.files_round.get_untracked() != files {
            document.files_round.set(files);
            document.refresh_files();
        }
        document.log_round.set_if_changed(log::round());
        self.beats = self.beats.wrapping_add(1);
        let changes = document.running.get_untracked() == Running::Yes
            || document.sight.numbers.get_untracked();
        if changes && self.beats.is_multiple_of(2) {
            document.pulse.update(|p| *p = p.wrapping_add(1));
        }
        let kept = untrack(|| document.layout.kept());
        if kept != self.written
            && let Some(keeper) = document.keeper()
        {
            keeper.keep_layout(&kept);
            self.written = kept;
        }
    }
}
impl Widget for Window {
    fn mounted(&mut self, cx: &mut EventCx<'_>) {
        cx.start_timer(LOOK);
    }
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let high = |i: usize| cx.child_hints()[i].height.preferred;
        let top = r.y() + high(0);
        let tools = top + high(1);
        let split = (r.max.y - high(3)).max(tools);
        cx.place_child(0, Rect::new(r.x(), r.y(), r.max.x, top));
        cx.place_child(1, Rect::new(r.x(), top, r.max.x, tools));
        cx.place_child(2, Rect::new(r.x(), tools, r.max.x, split));
        cx.place_child(3, Rect::new(r.x(), split, r.max.x, r.max.y));
        cx.place_child(4, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::BAR);
        if self.document.running.get() == Running::Yes {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let document = self.document;
        let k = match event {
            Event::Timer(_) => {
                self.look();
                if document.refine() {
                    cx.request_animation();
                }
                self.relay(cx);
                cx.start_timer(LOOK);
                return Propagation::Stop;
            }
            Event::AnimationFrame { elapsed } => {
                if document.running.get_untracked() == Running::Yes {
                    let step = match self.time.replace(*elapsed) {
                        Some(before) => self.pace.step(elapsed.saturating_sub(before)),
                        None => {
                            self.pace = Pace::default();
                            Duration::ZERO
                        }
                    };
                    document.advance(Some(step));
                    cx.request_animation();
                } else {
                    self.time = None;
                    if document.refine() {
                        cx.request_animation();
                    }
                }
                return Propagation::Stop;
            }
            Event::Key(_)
                if self
                    .relay
                    .as_ref()
                    .is_some_and(|r| r.is_over.get_untracked()) =>
            {
                return Propagation::Stop;
            }
            Event::Key(k) if k.pressed => k,
            _ => return Propagation::Continue,
        };
        let held = cx.modifiers();
        let sight = document.sight;
        // The scene cannot be seen, so nothing in it changes.
        if let Some(screen) = document.layout.front.get_untracked() {
            let Key::Character(key) = &k.key else {
                return Propagation::Continue;
            };
            match (key.to_lowercase().as_str(), held.command()) {
                ("w", true) => document.layout.leave(screen),
                ("s", true) => {
                    files::save(cx, document);
                }
                ("p", true) => document.play(),
                _ => return Propagation::Continue,
            }
            return Propagation::Stop;
        }
        match &k.key {
            Key::Named(NamedKey::Delete | NamedKey::Backspace) => document.delete(),
            Key::Named(NamedKey::F2) => hierarchy::rename(cx, document),
            Key::Named(NamedKey::Escape) => document.select(vec![]),
            Key::Character(key) => {
                let key = key.to_lowercase();
                match (key.as_str(), held.command(), held.shift) {
                    ("w", false, _) => sight.take(Tool::Move),
                    ("e", false, _) => sight.take(Tool::Turn),
                    ("r", false, _) => sight.take(Tool::Size),
                    ("f", false, _) => document.focus(),
                    ("f", true, true) => document.align_with_view(),
                    ("n", true, false) => {
                        files::start(cx, document, move || bars::first(&document.kinds()))
                    }
                    ("o", true, false) => files::open(cx, document),
                    ("s", true, false) => {
                        files::save(cx, document);
                    }
                    ("s", true, true) => {
                        files::save_as(cx, document);
                    }
                    ("z", true, false) => document.undo(),
                    ("z", true, true) | ("y", true, false) => document.redo(),
                    ("x", true, false) => cut(cx, document),
                    ("c", true, false) => copy(cx, document),
                    ("v", true, false) => paste(cx, document),
                    ("d", true, false) => document.duplicate(),
                    ("a", true, false) => document.select_all(),
                    ("g", true, false) => document.group(),
                    ("p", true, false) => document.play(),
                    ("p", true, true) => document.pause(),
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}

pub fn copy(cx: &mut EventCx<'_>, document: Document) {
    if let Some(text) = document.copied() {
        cx.set_clipboard_text(&text);
    }
}
pub fn cut(cx: &mut EventCx<'_>, document: Document) {
    copy(cx, document);
    document.delete();
}
pub fn paste(cx: &mut EventCx<'_>, document: Document) {
    if let Some(text) = cx.clipboard_text() {
        document.paste(&text);
    }
}

/// What is dragged, over everything else. The pointer goes through it.
struct Overlay {
    document: Document,
    /// Nothing can be clicked while the next editor takes over, as it would be lost.
    is_over: Option<Signal<bool>>,
    text: TextCache,
}
impl Widget for Overlay {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if let Some(dragged) = self.document.layout.drag.get() {
            dock::paint_drag(cx, &mut self.text, dragged);
        }
        if let Some(carried) = self.document.carried.get() {
            let name = carried.path.rsplit('/').next().unwrap_or_default();
            dock::ghost(cx, &mut self.text, name, carried.at);
        }
    }
    fn hit_test(&self, _: astra::Point, _: Rect) -> bool {
        self.is_over.is_some_and(|o| o.get_untracked())
    }
}
