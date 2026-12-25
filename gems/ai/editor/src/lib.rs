//! The panel "Behaviour" of the editor.
//!
//! It opens `.abehaviour` files. States are cards, those with others inside are boxes around
//! them, and ways are arrows. While a game runs, the cards show in which states somebody is, how
//! many are in each, and which ways were gone last and why. What is changed goes on in the game at
//! once.
//!
//! ```no_run
//! use ae_gem_ai::AiGem;
//! use astra_engine_client::prelude::*;
//!
//! let game = || {
//!     let mut app = App::new();
//!     app.add_gem(AiGem);
//!     app
//! };
//! let project = ae_editor::Project::new("my-game", game).panel(ae_gem_ai_editor::panel());
//! ```

mod canvas;
mod edit;
mod now;
mod side;
mod wires;
mod work;

use ae_editor::astra::layout::Axis;
use ae_editor::astra::reactive::{signal, untrack};
use ae_editor::astra::ui::{Element, EventCx};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, Splitter};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::{Desk, Panel};

use crate::work::Work;

/// The endings of files of behaviours.
const ENDING: &[&str] = &["abehaviour"];

/// The panel, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Behaviour", icons::GRAPH, body)
        .opens(ENDING)
        .own_screen()
}

fn body(desk: Desk) -> Element {
    let work = Work::new(desk);
    let sizes = [signal(1080.0), signal(480.0)];
    let right = Splitter::new(Axis::Vertical, sizes[1])
        .minimum(160.0, 120.0)
        .with(kit::plain(side::side(work)), now::now(work));
    let all = Splitter::new(Axis::Horizontal, sizes[0])
        .minimum(260.0, 320.0)
        .with(canvas::canvas(work), right);
    let hint = "Open a behaviour above, or make a new one";
    work.open
        .element(bar(work), all, hint, move || work.begin())
}

fn bar(work: Work) -> Element {
    let files = kit::button(icons::OPEN, "Open a behaviour", move |cx| {
        let now = untrack(|| work.open.path());
        let files = untrack(|| work.desk.files(ENDING)).into_iter().map(|path| {
            let is_open = now.as_ref() == Some(&path);
            let file = path.clone();
            let pick = move |_: &mut EventCx<'_>| work.desk.open(Some(&file));
            MenuEntry::item(path, None, pick)
                .icon(icons::GRAPH)
                .selected(is_open)
        });
        let new = MenuEntry::item("New behaviour", None, move |_| work.create()).icon(icons::NEW);
        let entries = files.chain([MenuEntry::separator(), new]).collect();
        Dropdown::new(entries).open(cx);
    });
    let undo = kit::button(icons::UNDO, "Undo in the behaviour", move |_| {
        work.step(true);
    });
    let redo = kit::button(icons::REDO, "Redo in the behaviour", move |_| {
        work.step(false);
    });
    kit::bar(
        files,
        move || work.open.path(),
        "Open a behaviour",
        vec![vec![undo, redo]],
        move || work.trouble.get(),
    )
}
