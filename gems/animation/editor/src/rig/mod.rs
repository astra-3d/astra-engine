//! The panel "Movement": joints, hands, feet and faces are moved by hand.

mod edit;
mod grips;
mod list;
mod side;
mod work;

use std::time::Duration;

use ae_editor::astra::layout::{Axis, Extent, SizeHint};
use ae_editor::astra::reactive::{signal, untrack};
use ae_editor::astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Widget,
};
use ae_editor::astra::widgets::{Dropdown, MenuEntry, ScrollArea, Splitter, TextCache};
use ae_editor::astra::{Key, NamedKey, Point, Rect};
use ae_editor::kit::{self, Pictured, icons};
use ae_editor::timeline::Act;
use ae_editor::{Desk, Panel};

use self::work::{Tool, Work};

const ENDING: &[&str] = &[ae_gem_animation::CLIP];

pub fn panel() -> Panel {
    Panel::new("Movement", icons::MARK, body).opens(ENDING)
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
    let picture = Element::new(Over).children([picture, grips::grips(work)]);
    let sizes = [signal(230.0), signal(560.0), signal(420.0)];
    let above = Splitter::new(Axis::Horizontal, sizes[1])
        .minimum(240.0, 330.0)
        .with(picture, Element::new(Ground).child(side::side(work)));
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
    let clock = Element::new(Clock { work, time: None }).child(all);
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
    let top = Top {
        work,
        texts: Default::default(),
    };
    Element::new(top).children([files, undo, redo, shift, turn, feet, key, play])
}

struct Top {
    work: Work,
    texts: [TextCache; 2],
}
impl Top {
    fn name(&self) -> String {
        let path = self.work.open.path();
        let name = path.as_deref().and_then(|p| p.rsplit('/').next());
        name.unwrap_or("Open a movement").to_owned()
    }
}
impl Widget for Top {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        // The name has to be asked here too, so that the buttons move along with it.
        let _ = self.name();
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::fixed(crate::BAR))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let is_open = self.work.open.path().is_some();
        let mut x = r.x() + 8.0;
        for i in 0..cx.child_count() {
            let place = Rect::from_xywh(x, r.center().y - 13.0, 26.0, 26.0);
            let is_seen = i == 0 || is_open;
            cx.place_child(i, if is_seen { place } else { Rect::ZERO });
            x += 28.0;
            // Gaps between what belongs together.
            match i {
                0 => x += 2.0 + kit::width(&self.name()) + 14.0,
                2 | 4 | 6 => x += 12.0,
                _ => {}
            }
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
        let middle = r.center().y;
        let name = self.name();
        let left = r.x() + 38.0;
        let [title, trouble] = &mut self.texts;
        kit::line(cx, title, &name, [left, r.max.x], middle, kit::TITLE);
        if let Some(text) = self.work.trouble.get() {
            let left = left + kit::width(&name) + 14.0 + 7.0 * 28.0 + 48.0;
            kit::line(
                cx,
                trouble,
                &text,
                [left, r.max.x - 10.0],
                middle,
                kit::WRONG,
            );
        }
    }
}

/// Two things over each other.
struct Over;
impl Widget for Over {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        (0..cx.child_count()).for_each(|i| cx.place_child(i, r));
    }
}

/// The ground below settings.
struct Ground;
impl Widget for Ground {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0.0, 0.0), Extent::expanding(0.0, 0.0))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        cx.place_child(0, r);
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, kit::BAR);
    }
}

/// Lets time go on while the movement plays.
struct Clock {
    work: Work,
    time: Option<Duration>,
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
        if self.work.plays.get() && !cx.rect().is_empty() {
            cx.request_animation();
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::AnimationFrame { elapsed } => {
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
