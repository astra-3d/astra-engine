//! The panel "Film" of the editor.
//!
//! It opens `.afilm` files. The scene that is open is seen beside a timeline with cameras, shots,
//! characters, sounds, effects and marks. Whatever is chosen is moved and turned in the picture,
//! and gets a key at the time that is shown.
//!
//! ```no_run
//! let project = ae_editor::Project::new("my-game", astra_engine_client::prelude::App::new)
//!     .panel(ae_gem_film_editor::panel());
//! ```
//!
//! The game needs the gem of `ae-gem-film-client` for it.

mod add;
mod edit;
mod grips;
mod side;
mod tried;
mod work;

use ae_editor::astra::layout::{Axis, Extent, SizeHint};
use ae_editor::astra::reactive::{signal, untrack};
use ae_editor::astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget,
};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, Splitter};
use ae_editor::astra::{Point, Rect};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::timeline::Act;
use ae_editor::{Desk, Panel};

use crate::work::{Tool, Work};

const ENDING: &[&str] = &[ae_gem_film::REEL];

/// The panel, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Film", icons::SCENE, body).opens(ENDING)
}

fn body(desk: Desk) -> Element {
    let work = Work::new(desk);
    let preview = work.preview.get_untracked();
    let picture = preview.element("Film preview", move |_| work.watch());
    let picture = kit::over([picture, grips::grips(work)]);
    let sizes = [signal(720.0), signal(420.0)];
    let above = Splitter::new(Axis::Horizontal, sizes[0])
        .minimum(260.0, 300.0)
        .with(picture, kit::plain(side::side(work)));
    let timeline = work.sheet.element(
        "Timeline of the film",
        move || work.seconds(),
        move || work.lines(),
        move |act| work.act(act),
    );
    let all = Splitter::new(Axis::Vertical, sizes[1])
        .minimum(160.0, 90.0)
        .with(above, timeline);
    let all = Element::new(Sync(work)).child(all);
    let hint = "Open a film above, or make a new one";
    work.open
        .element(bar(work), all, hint, move || work.begin())
}

fn bar(work: Work) -> Element {
    let files = kit::button(icons::OPEN, "Open a film", move |cx| {
        let now = untrack(|| work.open.path());
        let files = untrack(|| work.desk.files(ENDING)).into_iter().map(|path| {
            let is_open = now.as_ref() == Some(&path);
            let file = path.clone();
            let pick = move |_: &mut EventCx<'_>| work.desk.open(Some(&file));
            MenuEntry::item(path, None, pick)
                .icon(icons::SCENE)
                .selected(is_open)
        });
        let new = MenuEntry::item("New film", None, move |_| work.create()).icon(icons::NEW);
        let entries = files.chain([MenuEntry::separator(), new]).collect();
        Dropdown::new(entries).open(cx);
    });
    let undo = kit::button(icons::UNDO, "Undo in the film", move |_| {
        work.open.step(true)
    });
    let redo = kit::button(icons::REDO, "Redo in the film", move |_| {
        work.open.step(false)
    });
    let add = kit::button(icons::PLUS, "Add to the film", move |cx| {
        Dropdown::new(untrack(|| add::menu(work))).open(cx);
    });
    let key = kit::button(icons::MARK, "Put a key for what is chosen", move |_| {
        if let Some(track) = untrack(|| work.track()) {
            work.add_at(&track, work.sheet.time.get_untracked());
        }
    });
    let tool = |own: Tool, icon, name| {
        let act = move |_: &mut EventCx<'_>| work.tool.set_if_changed(own);
        kit::changing(move || (icon, work.tool.get() == own), name, act)
    };
    let shift = tool(Tool::Move, icons::MOVE, "Move  ·  W");
    let turn = tool(Tool::Turn, icons::TURN, "Turn  ·  E");
    let preview = work.preview.get_untracked();
    let through = kit::changing(
        move || (icons::EYE, work.preview.get_untracked().is_through()),
        "See it as in the film",
        move |_| preview.look_through(!untrack(|| preview.is_through())),
    );
    let start = kit::button(icons::RESET, "Back to the beginning", move |_| {
        work.act(Act::Seek(0.0));
    });
    let play = kit::changing(
        move || {
            let plays = work.plays.get();
            (if plays { icons::PAUSE } else { icons::PLAY }, plays)
        },
        "Play or pause the film",
        move |_| work.act(Act::Play),
    );
    let groups = vec![
        vec![undo, redo],
        vec![add, key],
        vec![shift, turn, through],
        vec![start, play],
    ];
    kit::bar(
        files,
        move || work.open.path(),
        "Open a film",
        groups,
        move || work.trouble.get(),
    )
}

/// Brings the preview in step with the film, the scene and the time, but only while it is seen.
struct Sync(Work);
impl Widget for Sync {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if !cx.rect().is_empty() && self.0.is_behind() {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        if !matches!(event, Event::AnimationFrame { .. }) {
            return Propagation::Continue;
        }
        if !cx.rect().is_empty() && untrack(|| self.0.is_behind()) {
            untrack(|| self.0.sync());
            cx.request_paint();
        }
        Propagation::Stop
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}
