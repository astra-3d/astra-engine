//! The panel "Movement": joints, hands, feet and faces are moved by hand.

mod edit;
mod grips;
mod list;
mod side;
mod work;

use std::time::Duration;

use ae_editor::astra::layout::{Axis, Extent, SizeHint};
use ae_editor::astra::reactive::{Signal, signal, untrack};
use ae_editor::astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget,
};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, ScrollArea, Splitter};
use ae_editor::astra::{Key, NamedKey, Point, Rect};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::timeline::Act;
use ae_editor::{Desk, Panel};

use self::work::{Tool, Work};

const ENDING: &[&str] = &[ae_gem_animation::CLIP];

pub fn panel() -> Panel {
    Panel::new("Movement", icons::MARK, body)
        .opens(ENDING)
        .own_screen()
}

fn body(desk: Desk) -> Element {
    let work = Work::new(desk);
    let search = signal(String::new());
    let left = Element::new(crate::Stack(crate::BAR)).children([
        kit::search(
            search,
            "Search joints and shapes",
            "Search joints and shapes",
        ),
        ScrollArea::new().with(list::list(work, search)),
    ]);
    let preview = work.preview.get_untracked();
    let picture = preview.element("Movement preview", move |preview| work.watch(preview));
    let picture = kit::over([picture, grips::grips(work)]);
    let sizes = [signal(230.0), signal(560.0), signal(420.0)];
    let above = Splitter::new(Axis::Horizontal, sizes[1])
        .minimum(240.0, 330.0)
        .with(picture, kit::plain(side::side(work)));
    let timeline = work.sheet.element(
        "Keys",
        move || work.seconds(),
        move || work.lines(),
        move |act| work.act(act),
    );
    let right = Splitter::new(Axis::Vertical, sizes[2])
        .minimum(160.0, 90.0)
        .with(above, timeline);
    let all = Splitter::new(Axis::Horizontal, sizes[0])
        .minimum(140.0, 420.0)
        .with(left, right);
    let clock = Element::new(Clock {
        work,
        time: None,
        sizes,
        known: None,
    })
    .child(all);
    let hint = "Open a movement above, or make a new one";
    work.open
        .element(bar(work), clock, hint, move || work.begin())
}

fn bar(work: Work) -> Element {
    let files = kit::button(icons::OPEN, "Open a movement", move |cx| {
        let now = untrack(|| work.open.path());
        let files = untrack(|| work.desk.files(ENDING)).into_iter().map(|path| {
            let is_open = now.as_ref() == Some(&path);
            let file = path.clone();
            let pick = move |_: &mut EventCx<'_>| work.desk.open(Some(&file));
            MenuEntry::item(path, None, pick)
                .icon(icons::MARK)
                .selected(is_open)
        });
        let new = MenuEntry::item("New movement", None, move |_| work.create()).icon(icons::NEW);
        let entries = files.chain([MenuEntry::separator(), new]).collect();
        Dropdown::new(entries).open(cx);
    });
    let undo = kit::button(icons::UNDO, "Undo in the movement", move |_| {
        work.open.step(true);
    });
    let redo = kit::button(icons::REDO, "Redo in the movement", move |_| {
        work.open.step(false);
    });
    let tool = |own: Tool, icon, name| {
        let act = move |_: &mut EventCx<'_>| work.tool.set_if_changed(own);
        kit::changing(move || (icon, work.tool.get() == own), name, act)
    };
    let shift = tool(Tool::Move, icons::MOVE, "Move  ·  W");
    let turn = tool(Tool::Turn, icons::TURN, "Turn  ·  E");
    let feet = kit::button(icons::FEET, "Hold both feet where they are", move |_| {
        work.hold_feet();
    });
    let key = kit::button(icons::MARK, "Put a key for what is chosen", move |_| {
        if let Some(control) = untrack(|| work.control()) {
            work.add_key(&control, work.sheet.time.get_untracked());
        }
    });
    let play = kit::changing(
        move || {
            let plays = work.plays.get();
            (if plays { icons::PAUSE } else { icons::PLAY }, plays)
        },
        "Play or pause the movement",
        move |_| work.act(Act::Play),
    );
    let groups = vec![
        vec![undo, redo],
        vec![shift, turn],
        vec![feet, key],
        vec![play],
    ];
    kit::bar(
        files,
        move || work.open.path(),
        "Open a movement",
        groups,
        move || work.trouble.get(),
    )
}

/// Lets time go on while the movement plays.
struct Clock {
    work: Work,
    time: Option<Duration>,
    /// The width of the list, that of the picture, and its height.
    sizes: [Signal<f32>; 3],
    /// The size of everything for which they are right.
    known: Option<[f32; 2]>,
}
impl Clock {
    /// What is at the right and below keeps its size when the window changes.
    fn fit(&mut self, r: Rect) {
        let now = [r.width(), r.height()];
        let [_, wide, high] = self.sizes;
        if let Some(was) = self.known.replace(now) {
            for (size, i) in [(wide, 0), (high, 1)] {
                let new = size.get_untracked() + now[i] - was[i];
                size.set_if_changed(new.max(160.0));
            }
        } else {
            let settings = (now[0] * 0.22).clamp(330.0, 420.0);
            wide.set(now[0] - self.sizes[0].get_untracked() - settings);
            high.set(now[1] * 0.62);
        }
    }
    fn is_right(&self, r: Rect) -> bool {
        r.is_empty() || self.known == Some([r.width(), r.height()])
    }
}
impl Widget for Clock {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        if (self.work.plays.get() && !cx.rect().is_empty()) || !self.is_right(cx.rect()) {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::AnimationFrame { elapsed } => {
                if !self.is_right(cx.rect()) {
                    self.fit(cx.rect());
                }
                if !self.work.plays.get_untracked() || cx.rect().is_empty() {
                    self.time = None;
                    return Propagation::Stop;
                }
                let before = self.time.replace(*elapsed).unwrap_or(*elapsed);
                let step = elapsed
                    .saturating_sub(before)
                    .min(Duration::from_millis(100));
                self.work.advance(step.as_secs_f32());
                cx.request_animation();
            }
            Event::Key(k) if k.pressed && !k.modifiers.command() => {
                let is_space =
                    k.key.is(NamedKey::Space) || matches!(&k.key, Key::Character(c) if c == " ");
                if !is_space {
                    return Propagation::Continue;
                }
                self.work.act(Act::Play);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn hit_test(&self, _: Point, _: Rect) -> bool {
        false
    }
}
