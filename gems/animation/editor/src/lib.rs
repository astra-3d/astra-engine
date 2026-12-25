//! The panels "Animation" and "Movement" of the editor.
//!
//! The first opens `.agraph` files: states as cards, ways as wires, the movements of the model, a
//! timeline with moments, and a character that shows at once what a change does. While a game
//! runs, the cards show what the selected character does, and changes arrive there too.
//!
//! ```no_run
//! let project = ae_editor::Project::new("my-game", astra_engine_client::prelude::App::new)
//!     .panel(ae_gem_animation_editor::panel())
//!     .panel(ae_gem_animation_editor::movement());
//! ```

mod asks;
mod canvas;
mod clips;
mod edit;
mod fields;
mod open;
mod outline;
mod place;
mod rig;
mod side;
mod timeline;
mod tried;
mod tries;
mod way;
mod wires;

use std::time::Duration;

use ae_editor::astra::Rect;
use ae_editor::astra::layout::{Axis, Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, signal, untrack};
use ae_editor::astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, TimerId, Widget,
};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, ScrollArea, Splitter, TextCache};
use ae_editor::astra::{Key, NamedKey};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::{Desk, Panel};
use ae_gem_animation::{Layer, Machine, State};

use crate::open::{ENDING, Open};
use crate::place::Place;

/// How high the bar at the top is.
const BAR: f32 = 34.0;

/// The panel, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Animation", icons::PERSON, body)
        .opens(ENDING)
        .own_screen()
}

/// The panel "Movement", in which `.aclip` files are made: joints, hands, feet and faces are
/// taken hold of, and keys are put on a timeline.
pub fn movement() -> Panel {
    rig::panel()
}

fn body(desk: Desk) -> Element {
    let open = Open::new(desk);
    let search = signal(String::new());
    let clips = Element::new(Stack(BAR)).children([
        kit::search(search, "Search movements", "Search movements"),
        ScrollArea::new().with(clips::Clips::element(open, search)),
    ]);
    let preview = open.preview.get_untracked();
    let picture = preview.element("Preview", move |preview| open.watch_preview(preview));
    let below = Element::new(Halves)
        .children([ScrollArea::new().with(tries::tries(open)), side::side(open)]);
    let sizes = Sizes {
        left: signal(230.0),
        middle: signal(900.0),
        outline: signal(300.0),
        graph: signal(560.0),
        picture: signal(320.0),
        known: None,
    };
    let left = Splitter::new(Axis::Vertical, sizes.outline)
        .minimum(80.0, 120.0)
        .with(
            Element::new(Ground).child(ScrollArea::new().with(outline::outline(open))),
            clips,
        );
    let right = Splitter::new(Axis::Vertical, sizes.picture)
        .minimum(120.0, 160.0)
        .with(picture, below);
    let states = Element::new(Stack(way::HIGH)).children([way::way(open), canvas::canvas(open)]);
    let graph = Splitter::new(Axis::Vertical, sizes.graph)
        .minimum(120.0, 110.0)
        .with(states, timeline::timeline(open));
    let middle = Splitter::new(Axis::Horizontal, sizes.middle)
        .minimum(240.0, 260.0)
        .with(graph, right);
    let all = Splitter::new(Axis::Horizontal, sizes.left)
        .minimum(120.0, 420.0)
        .with(left, middle);
    let whole = Element::new(Whole {
        open,
        sizes,
        timer: None,
        rounds: 0,
        text: TextCache::default(),
    });
    whole.children([bar(open), all])
}

/// The names of files and layers, and the buttons beside them.
fn bar(open: Open) -> Element {
    let files = kit::button(icons::OPEN, "Open a graph", move |cx| {
        let now = open.path.get_untracked();
        let files = untrack(|| open.desk.files(ENDING)).into_iter().map(|path| {
            let is_open = now.as_ref() == Some(&path);
            let file = path.clone();
            let pick = move |_: &mut EventCx<'_>| open.desk.open(Some(&file));
            MenuEntry::item(path, None, pick)
                .icon(icons::GRAPH)
                .selected(is_open)
        });
        let new = MenuEntry::item("New graph", None, move |_| open.create()).icon(icons::NEW);
        let entries = files.chain([MenuEntry::separator(), new]).collect();
        Dropdown::new(entries).open(cx);
    });
    let layers = kit::button(icons::LIST, "Layers", move |cx| {
        let now = open.place.get_untracked().layer;
        let names: Vec<_> = open.graph.with(|g| {
            let all = g.layers.iter().enumerate();
            all.map(|(i, l)| side::layer_name(i, &l.joint)).collect()
        });
        let layers = names.into_iter().enumerate().map(|(i, name)| {
            let pick = move |_: &mut EventCx<'_>| {
                open.go_to(Place::layer(i));
            };
            MenuEntry::item(name, None, pick).selected(i == now)
        });
        let new = MenuEntry::item("Add a layer", None, move |_| {
            open.edit("", |g| {
                g.layers.push(Layer {
                    machine: Machine {
                        states: vec![State {
                            name: "Free".into(),
                            ..State::default()
                        }],
                        ..Machine::default()
                    },
                    ..Layer::default()
                });
            });
            let last = open.graph.with(|g| g.layers.len()).saturating_sub(1);
            open.go_to(Place::layer(last));
        });
        let entries = layers
            .chain([MenuEntry::separator(), new.icon(icons::PLUS)])
            .collect();
        Dropdown::new(entries).open(cx);
    });
    let models = kit::button(icons::PERSON, "Model of the preview", move |cx| {
        let now = open.model.get_untracked();
        let models = untrack(|| open.models()).into_iter().map(|path| {
            let is_shown = now.as_ref() == Some(&path);
            let model = path.clone();
            let pick = move |_: &mut EventCx<'_>| open.show_model(Some(model.clone()));
            MenuEntry::item(path, None, pick)
                .icon(icons::MODEL)
                .selected(is_shown)
        });
        Dropdown::new(models.collect()).open(cx);
    });
    let undo = kit::button(icons::UNDO, "Undo in the graph", move |_| open.step(true));
    let redo = kit::button(icons::REDO, "Redo in the graph", move |_| open.step(false));
    Element::new(Top {
        open,
        texts: Default::default(),
    })
    .children([files, layers, models, undo, redo])
}

struct Top {
    open: Open,
    texts: [TextCache; 4],
}
impl Top {
    /// The names behind the first three buttons.
    fn names(&self) -> [String; 3] {
        let open = self.open;
        let last = |path: Option<String>, none: &str| {
            let name = path.as_deref().and_then(|p| p.rsplit('/').next());
            name.unwrap_or(none).to_owned()
        };
        let layer = open.place.get().layer;
        let joint = open
            .graph
            .with(|g| g.layers.get(layer).map(|l| l.joint.clone()));
        [
            last(open.path.get(), "Open a graph"),
            joint.map_or(String::new(), |j| side::layer_name(layer, &j)),
            last(open.model.get(), "No model"),
        ]
    }
}
impl Widget for Top {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        // The names have to be asked here too, so that the buttons move along with them.
        let _ = self.names();
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(BAR))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let y = r.center().y - 13.0;
        let mut x = r.x() + 8.0;
        for (i, name) in self.names().iter().enumerate() {
            cx.place_child(i, Rect::from_xywh(x, y, 26.0, 26.0));
            x += 30.0 + kit::width(name) + 14.0;
        }
        for i in 3..5 {
            cx.place_child(i, Rect::from_xywh(x, y, 26.0, 26.0));
            x += 28.0;
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
        let mut x = r.x() + 8.0;
        let names = self.names();
        let middle = r.center().y;
        for (name, cache) in names.iter().zip(&mut self.texts) {
            let room = [x + 30.0, r.max.x];
            kit::line(cx, cache, name, room, middle, kit::TITLE);
            x += 30.0 + kit::width(name) + 14.0;
        }
        x += 64.0;
        let live = self.open.live.with(|l| l.is_game);
        let (text, ink) = match self.open.trouble.get() {
            Some(trouble) => (trouble, kit::WRONG),
            None if live && self.open.desk.is_playing() => ("From the game".into(), kit::GO),
            None => return,
        };
        kit::line(
            cx,
            &mut self.texts[3],
            &text,
            [x, r.max.x - 10.0],
            middle,
            ink,
        );
    }
}

/// The first child has a height, and the second one gets the rest.
struct Stack(f32);
impl Widget for Stack {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let top = Rect::from_xywh(r.x() + 8.0, r.y(), r.width() - 12.0, self.0);
        cx.place_child(0, top);
        cx.place_child(1, Rect::new(r.x(), top.max.y, r.max.x, r.max.y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
    }
}

/// What can be tried above what is set. The first gets as much as it needs, up to a part.
struct Halves;
impl Widget for Halves {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let wish = cx.child_hints()[0].height.preferred;
        let high = wish.min(r.height() * 0.45);
        cx.place_child(0, Rect::from_xywh(r.x(), r.y(), r.width(), high));
        cx.place_child(1, Rect::new(r.x(), r.y() + high, r.max.x, r.max.y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
    }
}

/// Where the parts end. What is at the right and below keeps its size when the window changes.
struct Sizes {
    left: Signal<f32>,
    middle: Signal<f32>,
    outline: Signal<f32>,
    graph: Signal<f32>,
    picture: Signal<f32>,
    /// The size for which they are right.
    known: Option<[f32; 2]>,
}
impl Sizes {
    fn fit(&mut self, r: Rect) {
        let now = [r.width(), r.height()];
        match self.known.replace(now) {
            None => {
                let right = (now[0] * 0.27).clamp(300.0, 460.0);
                self.left.set((now[0] * 0.15).clamp(180.0, 280.0));
                self.middle.set(now[0] - self.left.get_untracked() - right);
                self.outline.set(now[1] * 0.42);
                self.graph
                    .set(now[1] - (now[1] * 0.25).clamp(130.0, 230.0) - BAR);
                self.picture.set(now[1] * 0.42);
            }
            Some(was) => {
                let grow = |size: Signal<f32>, by: f32| {
                    size.set_if_changed((size.get_untracked() + by).max(120.0));
                };
                grow(self.middle, now[0] - was[0]);
                grow(self.graph, now[1] - was[1]);
            }
        }
    }
    fn is_right(&self, r: Rect) -> bool {
        r.is_empty() || self.known == Some([r.width(), r.height()])
    }
}

/// The ground below a list.
struct Ground;
impl Widget for Ground {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, Rect::new(r.x(), r.y() + 6.0, r.max.x, r.max.y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
    }
}

/// Everything. It opens files when they are asked for and seen, and writes what has changed.
struct Whole {
    open: Open,
    sizes: Sizes,
    timer: Option<TimerId>,
    rounds: u32,
    text: TextCache,
}
impl Whole {
    const LOOK: Duration = Duration::from_millis(250);
}
impl Widget for Whole {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let is_open = self.open.path.with(Option::is_some);
        cx.place_child(0, Rect::from_xywh(r.x(), r.y(), r.width(), BAR));
        if is_open {
            cx.place_child(1, Rect::new(r.x(), r.y() + BAR, r.max.x, r.max.y));
        } else {
            cx.place_child(1, Rect::ZERO);
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if self.open.desk.file() != self.open.path.get()
            || self.timer.is_none()
            || !self.sizes.is_right(cx.rect())
        {
            cx.request_animation();
        }
        if self.open.path.with(Option::is_none) {
            let text = "Open a graph above, or make a new one";
            let r = cx.rect();
            let left = r.center().x - kit::width(text) / 2.0;
            kit::line(
                cx,
                &mut self.text,
                text,
                [left, r.max.x],
                r.center().y,
                kit::LABEL,
            );
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::AnimationFrame { .. } => {
                self.open.follow_desk();
                if !self.sizes.is_right(cx.rect()) {
                    self.sizes.fit(cx.rect());
                }
                if self.timer.is_none() {
                    self.timer = Some(cx.start_timer(Self::LOOK));
                }
            }
            Event::Timer(timer) if self.timer == Some(*timer) => {
                self.timer = Some(cx.start_timer(Self::LOOK));
                self.rounds = self.rounds.wrapping_add(1);
                if self.open.is_calm() {
                    if untrack(|| self.open.is_changed()) {
                        self.open.save();
                    } else if self.rounds.is_multiple_of(4) && !cx.rect().is_empty() {
                        self.open.look_again();
                        self.open.look_at_motions();
                    }
                }
            }
            Event::WindowFocusLost => {
                self.open.save();
                return Propagation::Continue;
            }
            Event::Key(k)
                if k.pressed
                    && k.modifiers.command()
                    && matches!(&k.key, Key::Character(c) if c.eq_ignore_ascii_case("z")) =>
            {
                self.open.step(!k.modifiers.shift);
            }
            Event::Key(k) if k.pressed && k.key.is(NamedKey::Escape) => {
                self.open.choose([]);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
}
impl Drop for Whole {
    fn drop(&mut self) {
        // The window may be closed before the timer.
        if self.open.graph.is_alive() {
            self.open.save();
        }
    }
}
