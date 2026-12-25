//! The panel "Material" of the editor, and the panel "Paint" with the brush.
//!
//! It opens `.amaterial` files. A graph is shown as cards and wires, with the values of the card
//! that is selected beside it. A file that only has other values than another one shows those. A
//! preview shows every change at once, and so does a game that runs.
//!
//! ```no_run
//! use ae_gem_material_client::MaterialGem;
//! use astra_engine_client::prelude::*;
//!
//! let game = || {
//!     let mut app = App::new();
//!     app.add_gem(MaterialGem);
//!     app
//! };
//! let project = ae_editor::Project::new("my-game", game)
//!     .panel(ae_gem_material_editor::panel())
//!     .panel(ae_gem_material_editor::paint());
//! ```

mod brush;
mod cards;
mod edit;
mod side;
mod tried;
mod work;

use ae_editor::astra::layout::Axis;
use ae_editor::astra::nodegraph::Edit;
use ae_editor::astra::reactive::{signal, untrack};
use ae_editor::astra::ui::{Element, EventCx};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, Splitter};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::{Desk, Panel};

pub use crate::brush::paint;

use crate::edit::Order;
use crate::work::{MODELS, Work};

/// The endings of files of materials.
const ENDING: &[&str] = &["amaterial"];

/// The endings of files that a graph can use.
const USED: &[&str] = &["amaterial", "wgsl"];

/// The ways to put nodes in order.
const ORDERS: [(&str, Order); 7] = [
    ("In columns, along the wires", Order::Columns),
    ("Left sides on a line", Order::Left),
    ("Right sides on a line", Order::Right),
    ("Upper sides on a line", Order::Top),
    ("Lower sides on a line", Order::Bottom),
    ("The same room from left to right", Order::Across),
    ("The same room from top to bottom", Order::Down),
];

/// The panel, for [`Project::panel`](ae_editor::Project::panel).
pub fn panel() -> Panel {
    Panel::new("Material", icons::PALETTE, body)
        .opens(ENDING)
        .own_screen()
}

fn body(desk: Desk) -> Element {
    let work = Work::new(desk);
    let preview = work.preview.get_untracked();
    let picture = preview.element("Material preview", move |preview| work.go_on(preview));
    let sizes = [signal(1180.0), signal(300.0)];
    let right = Splitter::new(Axis::Vertical, sizes[1])
        .minimum(120.0, 120.0)
        .with(picture, kit::plain(side::side(work)));
    let all = Splitter::new(Axis::Horizontal, sizes[0])
        .minimum(260.0, 280.0)
        .with(cards::cards(work), right);
    let hint = "Open a material above, or make a new one";
    work.open
        .element(bar(work), all, hint, move || work.begin())
}

fn bar(work: Work) -> Element {
    let files = kit::button(icons::OPEN, "Open a material", move |cx| {
        let now = untrack(|| work.open.path());
        let files = untrack(|| work.desk.files(ENDING)).into_iter().map(|path| {
            let is_open = now.as_ref() == Some(&path);
            let file = path.clone();
            let pick = move |_: &mut EventCx<'_>| work.desk.open(Some(&file));
            MenuEntry::item(path, None, pick)
                .icon(icons::PALETTE)
                .selected(is_open)
        });
        let new = MenuEntry::item("New graph", None, move |_| work.create());
        let mut entries: Vec<_> = files.collect();
        entries.extend([MenuEntry::separator(), new.icon(icons::NEW)]);
        if let Some(from) = now {
            let look = move |_: &mut EventCx<'_>| work.create_from(&from);
            let look = MenuEntry::item("New one with other values", None, look);
            entries.push(
                look.icon(icons::DUPLICATE)
                    .detail("The same nodes as the one that is open"),
            );
        }
        Dropdown::new(entries).open(cx);
    });
    let undo = kit::button(icons::UNDO, "Undo in the material", move |_| {
        work.open.step(true);
    });
    let redo = kit::button(icons::REDO, "Redo in the material", move |_| {
        work.open.step(false);
    });
    let add = kit::button(icons::PLUS, "Add a node", move |cx| {
        let at = work.middle();
        cards::pick(cx, work, cards::all(work, at), None);
    });
    let group = kit::button(icons::PART, "Put the nodes in a group", move |_| {
        cards::act(
            work,
            Edit::Group(work.chosen.get_untracked(), String::new()),
        );
    });
    let note = kit::button(icons::RENAME, "Add a note", move |_| {
        cards::act(work, Edit::Comment(work.middle(), String::new()));
    });
    let out = kit::button(icons::FILE, "Make a file of the chosen nodes", move |_| {
        work.take_out();
    });
    let order = kit::button(icons::LIST, "Put the nodes in order", move |cx| {
        let entries = ORDERS.map(|(name, order)| {
            MenuEntry::item(name, None, move |_: &mut EventCx<'_>| {
                work.put_in_order(order)
            })
        });
        Dropdown::new(entries.into()).open(cx);
    });
    let find = kit::button(icons::SEARCH, "Find a node of this graph", move |cx| {
        let nodes = untrack(|| cards::list(work));
        let entries = nodes.into_iter().map(|(id, name, about)| {
            let go = move |_: &mut EventCx<'_>| work.go_to(id);
            MenuEntry::item(name, None, go).detail(about)
        });
        let menu = Dropdown::new(entries.collect()).width(300.0);
        menu.searchable("Search this graph", "There is no such node.")
            .open(cx);
    });
    let alone = move || (icons::EYE, work.alone.get().is_some());
    let alone = kit::changing(alone, "Preview only the chosen node", move |_| {
        work.show_alone();
    });
    let fit = kit::button(icons::FIT, "See all nodes", move |_| {
        work.camera.set(None);
    });
    let shape = kit::button(icons::MODEL, "What the preview shows", move |cx| {
        let now = work.shape.get_untracked();
        let item = |name: String, icon| {
            let shape = name.clone();
            let pick = move |_: &mut EventCx<'_>| work.show_shape(shape.clone());
            let is_shown = now == name;
            MenuEntry::item(name, None, pick)
                .icon(icon)
                .selected(is_shown)
        };
        let forms = tried::FORMS.map(|form| item(form.to_owned(), icons::MODEL));
        let models = untrack(|| work.desk.files(MODELS));
        let models = models.into_iter().map(|m| item(m, icons::PERSON));
        let mut entries: Vec<_> = forms.into_iter().collect();
        entries.push(MenuEntry::separator());
        entries.extend(models);
        Dropdown::new(entries).open(cx);
    });
    let groups = vec![
        vec![undo, redo],
        vec![add, group, note, out],
        vec![find, order, fit],
        vec![alone, shape],
    ];
    kit::bar(
        files,
        move || work.open.path(),
        "Open a material",
        groups,
        move || work.trouble(),
    )
}
