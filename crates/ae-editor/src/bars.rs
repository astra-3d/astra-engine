//! The menus on top, the bar that starts the game, and the line at the bottom.

use crate::build::State;
use crate::dock::Dock;
use crate::document::{Document, Tool};
use crate::files;
use crate::hierarchy::rename;
use crate::look::{self, Icon, IconText, Pictured};
use crate::panel::Home;
use crate::parts::{button, colored};
use crate::screens;
use crate::stage::Running;
use crate::view::{SHOWS, Side};
use crate::window::{copy, cut, paste};
use astra::layout::{Extent, SizeHint};
use astra::reactive::untrack;
use astra::ui::{
    ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::{Dialog, Dropdown, MenuEntry, TextCache, TitleBar};
use astra::{NamedKey, Point, PointerButton, Rect, WindowAction};
use astra_engine_client::prelude::Vec3;
use astra_engine_client::scene::{
    CAMERA, LIGHT, Part, PartKinds, Patterns, SHAPE, SUN, SceneFile, Value,
};

/// Where the menus begin, after the name of the program.
const MENUS: f32 = 140.;

/// The scene of a new file: a floor, a box, a sun and a camera, so that there is something to
/// see and to play at once.
pub fn first(kinds: &PartKinds) -> SceneFile {
    let mut scene = SceneFile::default();
    let shape = |form: &str| Part::new(SHAPE).with("form", Value::Text(form.into()));
    let mut add = |name: &str, part, position, rotation, scale| {
        let part: Part = part;
        let company = kinds.company(&part.kind).map(|k| Part::new(k.key));
        let company: Vec<Part> = company.collect();
        let parts = [part].into_iter().chain(company).collect();
        let id = scene.add(name, None, parts);
        if let Some(object) = scene.get_mut(id) {
            (object.place.position, object.place.rotation) = (position, rotation);
            object.place.scale = scale;
        }
    };
    let one = [1.; 3];
    add(
        "Camera",
        Part::new(CAMERA),
        [0., 2.4, 7.],
        [-12., 0., 0.],
        one,
    );
    add("Sun", Part::new(SUN), [0., 6., 0.], [-50., 35., 0.], one);
    let floor = shape("Plane").with("color", Value::Vector([0.45, 0.47, 0.48]));
    add("Floor", floor, [0.; 3], [0.; 3], [20., 1., 20.]);
    add("Box", shape("Box"), [0., 0.5, 0.], [0.; 3], one);
    scene
}

/// `Ctrl` or `⌘` with a key, as the platform writes it.
fn keys(key: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("⌘{key}")
    } else {
        format!("Ctrl {}", key.replace('⇧', "Shift "))
    }
}
fn item(icon: Icon, title: &str, act: impl FnMut(&mut EventCx<'_>) + 'static) -> MenuEntry {
    MenuEntry::item(title, None, act).icon(icon)
}
/// The icon of an object with one part, or with none.
pub(crate) fn icon_of(parts: &[Part]) -> (Icon, astra::Color) {
    let Some(part) = parts.first() else {
        return (look::OBJECT, look::LABEL);
    };
    let (icon, color) = look::part(&part.kind);
    let icon = match part.settings.values().next() {
        Some(Value::Text(text)) => match text.as_str() {
            "Ball" => look::BALL,
            "Cylinder" => look::CYLINDER,
            "Cone" => look::CONE,
            "Capsule" => look::CAPSULE,
            "Plane" => look::PLANE,
            "In a cone" => look::SPOT,
            _ => icon,
        },
        _ => icon,
    };
    (icon, color)
}

type Build = fn(Document) -> Vec<MenuEntry>;
const ALL: [(&str, Build); 7] = [
    ("File", file),
    ("Edit", edit),
    ("Object", object),
    ("Play", play),
    ("View", view),
    ("Window", window),
    ("Help", help),
];

pub fn title_bar(document: Document) -> Element {
    let bar = Bar {
        document,
        icon: IconText::default(),
        texts: Default::default(),
    };
    let menus = ALL.map(|(name, build)| {
        Element::new(Head {
            document,
            name,
            build,
            text: TextCache::default(),
        })
    });
    TitleBar::new().with([Element::new(bar).children(menus)])
}
/// The name of the program, its menus, and the name of the scene in the middle.
struct Bar {
    document: Document,
    icon: IconText,
    texts: [TextCache; 2],
}
impl Widget for Bar {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(28.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let mut x = r.x() + MENUS;
        for i in 0..cx.child_count() {
            let wide = cx.child_hints()[i].preferred().width;
            cx.place_child(i, Rect::from_xywh(x, r.center().y - 12., wide, 24.));
            x += wide;
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let at = Point::new(r.x() + 16., r.center().y);
        self.icon.paint(cx, look::LOGO, at, 19., look::SELECTED);
        let [brand, title] = &mut self.texts;
        let brand = brand.get(cx.fonts(), "Astra Engine", &look::title());
        let y = |height: f32| (r.center().y - height / 2.).round();
        let corner = Point::new(r.x() + 32., y(brand.size().height));
        cx.list().text(corner, &brand, look::TITLE);
        let dot = if self.document.is_changed() {
            "  •"
        } else {
            ""
        };
        let name = format!("{}{dot}", self.document.title());
        let menus: f32 = ALL.iter().map(|(name, _)| head_width(name)).sum();
        let left = r.x() + MENUS + menus + 16.;
        let room = (r.max.x - left).max(0.);
        let name = title.get_elided(cx.fonts(), &name, &look::text(1.), room);
        let size = name.size();
        let x = (r.center().x - size.width / 2.).max(left).round();
        if room > 40. {
            cx.list()
                .text(Point::new(x, y(size.height)), &name, look::LABEL);
        }
    }
}
fn head_width(name: &str) -> f32 {
    look::width(name).ceil() + 18.
}
struct Head {
    document: Document,
    name: &'static str,
    build: Build,
    text: TextCache,
}
impl Head {
    fn open(&self, cx: &mut EventCx<'_>) {
        let entries = untrack(|| (self.build)(self.document));
        let r = cx.rect();
        Dropdown::new(entries).open_at(cx, r);
    }
}
impl Widget for Head {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        let wide = head_width(self.name);
        SizeHint::new(Extent::fixed(wide), Extent::fixed(24.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let near = cx.is_hovered() || cx.shows_focus();
        if near {
            cx.list().fill_rounded_rect(r, 4., look::CANVAS);
        }
        let ink = if near { look::TITLE } else { look::LABEL };
        let room = [r.x() + 9., r.max.x];
        crate::rows::line(cx, &mut self.text, self.name, room, r.center().y, ink);
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        match event {
            Event::PointerDown {
                button: PointerButton::Primary,
                ..
            } => self.open(cx),
            Event::Key(k)
                if k.pressed && (k.key.is(NamedKey::Enter) || k.key.is(NamedKey::ArrowDown)) =>
            {
                self.open(cx);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::Button
    }
    fn label(&self) -> Option<String> {
        Some(self.name.into())
    }
}

fn file(d: Document) -> Vec<MenuEntry> {
    let recent = d.keeper().map(|k| k.recent()).unwrap_or_default();
    let none = recent.is_empty();
    let recent = recent.into_iter().map(|path| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let folder = path.parent().map(|p| p.display().to_string());
        let entry = item(look::SCENE, &name, {
            let path = path.clone();
            move |cx| files::open_recent(cx, d, path.clone())
        });
        entry.detail(folder.unwrap_or_default())
    });
    vec![
        item(look::NEW, "New scene", move |cx| {
            files::start(cx, d, move || first(&d.kinds()))
        })
        .shortcut(keys("N")),
        item(look::OPEN, "Open scene…", move |cx| files::open(cx, d)).shortcut(keys("O")),
        MenuEntry::submenu("Open recent", None, recent.collect())
            .icon(look::RECENT)
            .disabled(none),
        MenuEntry::separator(),
        item(look::SAVE, "Save", move |cx| {
            files::save(cx, d);
        })
        .shortcut(keys("S")),
        item(look::SAVE_AS, "Save as…", move |cx| {
            files::save_as(cx, d);
        })
        .shortcut(keys("⇧S")),
        MenuEntry::separator(),
        item(look::QUIT, "Quit", move |cx| {
            files::before_leaving(cx, d, |cx| cx.window_action(WindowAction::Close));
        }),
    ]
}
fn edit(d: Document) -> Vec<MenuEntry> {
    let [undo, redo] = d.can();
    let first = [
        item(look::UNDO, "Undo", move |_| d.undo())
            .shortcut(keys("Z"))
            .disabled(!undo),
        item(look::REDO, "Redo", move |_| d.redo())
            .shortcut(keys("⇧Z"))
            .disabled(!redo),
        MenuEntry::separator(),
    ];
    let last = [
        MenuEntry::separator(),
        item(look::ALL, "Select all", move |_| d.select_all()).shortcut(keys("A")),
        item(look::NONE, "Select nothing", move |_| d.select(vec![])).shortcut("Esc"),
    ];
    let programs = [
        MenuEntry::separator(),
        MenuEntry::submenu("Open scripts with", None, programs(d)).icon(look::CODE),
    ];
    let all = first.into_iter().chain(selected(d)).chain(last);
    all.chain(programs).collect()
}
/// The programs that can open code.
fn programs(d: Document) -> Vec<MenuEntry> {
    let now = d.program.get();
    let mut all = crate::code::programs();
    if let Some(now) = now.as_ref().filter(|now| !all.contains(now)) {
        all.push(now.clone());
    }
    let entry = |program: crate::code::Program| {
        let is_now = now.as_ref() == Some(&program);
        let name = program.name.clone();
        let choose = move |_: &mut EventCx<'_>| d.write_code_with(Some(program.clone()));
        MenuEntry::item(name, None, choose)
            .icon(look::CODE)
            .selected(is_now)
    };
    let mut entries: Vec<_> = all.into_iter().map(entry).collect();
    let system = item(look::FILE, "System default", move |_| {
        d.write_code_with(None);
    });
    entries.push(system.selected(now.is_none()));
    entries.push(MenuEntry::separator());
    let other = item(look::OPEN, "Another program…", move |cx| {
        files::choose_program(cx, d);
    });
    entries.push(other);
    entries
}
/// What can be done with the selected objects.
fn selected(d: Document) -> Vec<MenuEntry> {
    let none = d.selection.with(Vec::is_empty);
    vec![
        item(look::CUT, "Cut", move |cx| cut(cx, d))
            .shortcut(keys("X"))
            .disabled(none),
        item(look::COPY, "Copy", move |cx| copy(cx, d))
            .shortcut(keys("C"))
            .disabled(none),
        item(look::PASTE, "Paste", move |cx| paste(cx, d)).shortcut(keys("V")),
        item(look::DUPLICATE, "Duplicate", move |_| d.duplicate())
            .shortcut(keys("D"))
            .disabled(none),
        item(look::RENAME, "Rename…", move |cx| rename(cx, d))
            .shortcut("F2")
            .disabled(none),
        item(look::BIN, "Delete", move |_| d.delete())
            .shortcut("Del")
            .disabled(none),
    ]
}
/// Everything that can be added, at a place or in the middle of the view.
pub fn objects(d: Document, at: Option<Vec3>) -> Vec<MenuEntry> {
    let add = move |title: &'static str, parts: Vec<Part>| {
        let icon = icon_of(&parts);
        MenuEntry::item(title, None, move |_| {
            d.add(title, parts.clone(), None, at);
        })
        .icon_in(icon)
    };
    let shape = |form: &'static str| {
        add(
            form,
            vec![Part::new(SHAPE).with("form", Value::Text(form.into()))],
        )
    };
    let shapes = ["Box", "Ball", "Cylinder", "Cone", "Capsule", "Plane"].map(shape);
    let models = d.files.get_untracked().with_endings(&["glb", "gltf"]);
    let no_models = models.is_empty();
    let models = models.into_iter().map(|path| {
        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
        let folder = path.rsplit_once('/').map(|(f, _)| f.to_owned());
        let entry = item(look::MODEL, &name, move |_| d.add_file(&path, at));
        entry.detail(folder.unwrap_or_default())
    });
    let own = d.files.get_untracked().with_endings(&[Patterns::EXTENSION]);
    let no_own = own.is_empty();
    let own = own.into_iter().map(|path| {
        let name = path.rsplit('/').next().unwrap_or_default().to_owned();
        let folder = path.rsplit_once('/').map(|(f, _)| f.to_owned());
        let entry = item(look::OBJECT, &name, move |_| d.add_file(&path, at));
        entry.detail(folder.unwrap_or_default())
    });
    let cone = Part::new(LIGHT).with("shines", Value::Text("In a cone".into()));
    let mut all = vec![
        add("Empty object", vec![]),
        MenuEntry::submenu("Shape", None, shapes.into()).icon(look::SHAPES),
        MenuEntry::submenu("Model", None, models.collect())
            .icon(look::MODEL)
            .disabled(no_models),
        MenuEntry::submenu("From a file", None, own.collect())
            .icon(look::OBJECT)
            .disabled(no_own),
        MenuEntry::separator(),
        add("Lamp", vec![Part::new(LIGHT)]),
        add("Spotlight", vec![cone]),
        add("Sun", vec![Part::new(SUN)]),
        MenuEntry::separator(),
        add("Camera", vec![Part::new(CAMERA)]),
    ];
    all.extend(offers(d, add));
    all
}
/// What the gems of the project offer, one menu below the other.
fn offers(
    d: Document,
    add: impl Fn(&'static str, Vec<Part>) -> MenuEntry,
) -> impl Iterator<Item = MenuEntry> {
    let kinds = d.kinds();
    let mut menus: Vec<(&'static str, Vec<MenuEntry>)> = vec![];
    for offer in kinds.offers() {
        let entry = add(offer.name, offer.parts.clone());
        match menus.iter_mut().find(|(name, _)| *name == offer.menu) {
            Some((_, entries)) => entries.push(entry),
            None => menus.push((offer.menu, vec![entry])),
        }
    }
    let line = (!menus.is_empty()).then(MenuEntry::separator);
    let menus = menus
        .into_iter()
        .map(|(name, entries)| MenuEntry::submenu(name, None, entries).icon(look::menu(name)));
    line.into_iter()
        .chain(menus)
        .collect::<Vec<_>>()
        .into_iter()
}
/// The menu over an object.
pub fn on_objects(d: Document) -> Vec<MenuEntry> {
    let inside = move |title: &'static str, parts: Vec<Part>| {
        let icon = icon_of(&parts);
        MenuEntry::item(title, None, move |_| {
            d.add(title, parts.clone(), d.active(), None);
        })
        .icon_in(icon)
    };
    let shape = |form: &'static str| {
        inside(
            form,
            vec![Part::new(SHAPE).with("form", Value::Text(form.into()))],
        )
    };
    let mut children = vec![
        inside("Empty object", vec![]),
        shape("Box"),
        shape("Ball"),
        shape("Cylinder"),
        inside("Lamp", vec![Part::new(LIGHT)]),
        inside("Camera", vec![Part::new(CAMERA)]),
    ];
    children.extend(offers(d, inside));
    let link = d.active().and_then(|id| d.now().get(id)?.pattern.clone());
    let file = match link {
        Some(path) => vec![
            MenuEntry::separator(),
            item(look::OPEN, "Open its file", move |cx| {
                open_link(cx, d, &path)
            }),
            item(look::CHAIN, "Unlink from its file", move |_| d.unlink()),
        ],
        None => vec![
            MenuEntry::separator(),
            item(look::OBJECT, "Make a file of it", move |_| d.make_pattern()),
        ],
    };
    let more = [
        MenuEntry::separator(),
        MenuEntry::submenu("Add inside", None, children).icon(look::ADD),
        item(look::GROUP, "Put into a group", move |_| d.group()).shortcut(keys("G")),
        item(look::POWER, "Turn on or off", move |_| {
            d.switch(&d.selected())
        }),
        item(look::SHOW, "Show", move |_| d.focus()).shortcut("F"),
    ];
    selected(d).into_iter().chain(file).chain(more).collect()
}
/// Opens the file that an object is linked to, to change all that are.
pub fn open_link(cx: &mut EventCx<'_>, d: Document, path: &str) {
    let full = d.files.get_untracked().folder.join(path);
    crate::files::open_recent(cx, d, full);
}
fn object(d: Document) -> Vec<MenuEntry> {
    let none = d.selection.with(Vec::is_empty);
    let more = [
        MenuEntry::separator(),
        item(look::GROUP, "Put into a group", move |_| d.group())
            .shortcut(keys("G"))
            .disabled(none),
        item(look::POWER, "Turn on or off", move |_| {
            d.switch(&d.selected())
        })
        .disabled(none),
        item(look::FROM_HERE, "Put it where the view is", move |_| {
            d.align_with_view()
        })
        .shortcut(keys("⇧F"))
        .disabled(none),
    ];
    objects(d, None).into_iter().chain(more).collect()
}
fn play(d: Document) -> Vec<MenuEntry> {
    let running = d.running.get();
    let (title, icon) = if running == Running::No {
        ("Play", (look::PLAY, look::GO))
    } else {
        ("Stop", (look::STOP, look::HALT))
    };
    vec![
        MenuEntry::item(title, None, move |_| d.play())
            .icon_in(icon)
            .shortcut(keys("P")),
        item(look::PAUSE, "Pause", move |_| d.pause())
            .shortcut(keys("⇧P"))
            .selected(running == Running::Paused)
            .disabled(running == Running::No),
        item(look::STEP, "One tick on", move |_| d.step()).disabled(running == Running::No),
    ]
}
/// What the picture of the scene shows, and the numbers over it.
pub fn views(d: Document) -> Vec<MenuEntry> {
    let s = d.sight;
    let now = s.shows.get();
    let shows = SHOWS.into_iter().map(|(shows, icon, name, what)| {
        item(icon, name, move |_| s.shows.set(shows))
            .detail(what)
            .selected(shows == now)
    });
    let numbers = item(look::STATISTICS, "Statistics", move |_| {
        s.numbers.update(|v| *v = !*v);
    });
    let numbers = numbers.selected(s.numbers.get());
    shows.chain([MenuEntry::separator(), numbers]).collect()
}
fn view(d: Document) -> Vec<MenuEntry> {
    let s = d.sight;
    let sides = Side::ALL.map(|side| item(side.icon(), side.name(), move |_| side.look(d)));
    let tool = |icon, title, tool, key: &str| {
        item(icon, title, move |_| s.take(tool))
            .shortcut(key)
            .selected(s.has(tool))
    };
    vec![
        item(look::SHOW, "Show what is selected", move |_| d.focus()).shortcut("F"),
        item(look::EVERYTHING, "Show everything", move |_| d.see_all()),
        MenuEntry::submenu("Look from", None, sides.into()).icon(look::LOOK_FROM),
        MenuEntry::submenu("Show", None, views(d)).icon(look::BALL),
        MenuEntry::separator(),
        tool(look::MOVE, "Move", Tool::Move, "W"),
        tool(look::TURN, "Turn", Tool::Turn, "E"),
        tool(look::SIZE, "Size", Tool::Size, "R"),
        item(look::SNAP, "In steps", move |_| s.snap.update(|v| *v = !*v)).selected(s.snap.get()),
        item(look::WORLD, "Along the world", move |_| {
            s.world.update(|v| *v = !*v)
        })
        .selected(s.world.get()),
        MenuEntry::separator(),
        item(look::GRID, "Grid", move |_| s.grid.update(|v| *v = !*v)).selected(s.grid.get()),
        item(look::SIGNS, "Icons", move |_| s.signs.update(|v| *v = !*v)).selected(s.signs.get()),
    ]
}
fn layouts(d: Document) -> Vec<MenuEntry> {
    let set = move |dock: &Dock| {
        d.layout.full.set(None);
        d.layout.dock.set(dock.clone());
    };
    let presets = Dock::presets().map(|(name, dock)| {
        let is_now = d.layout.dock.with(|now| *now == dock);
        item(look::LAYOUT, name, move |_| set(&dock)).selected(is_now)
    });
    let mut entries: Vec<_> = presets.into();
    entries.push(MenuEntry::separator());
    let saved = d.layout.saved.get();
    let removed = saved.iter().map(|(name, _)| {
        let gone = name.clone();
        item(look::BIN, name, move |_| {
            d.layout.saved.update(|s| s.retain(|(n, _)| *n != gone))
        })
    });
    let removed: Vec<_> = removed.collect();
    let none = saved.is_empty();
    for (name, dock) in saved {
        let is_now = d.layout.dock.with(|now| *now == dock);
        entries.push(item(look::MARK, &name, move |_| set(&dock)).selected(is_now));
    }
    if !none {
        entries.push(MenuEntry::separator());
    }
    entries.push(item(look::MARK, "Save this layout…", move |cx| {
        Dialog::prompt(cx, "Save this layout", "My layout".into(), move |name| {
            let name = name.trim().to_owned();
            if !name.is_empty() {
                let dock = d.layout.dock.get_untracked();
                d.layout.saved.update(|s| {
                    s.retain(|(n, _)| *n != name);
                    s.push((name, dock));
                });
            }
        });
    }));
    entries.push(
        MenuEntry::submenu("Delete a layout", None, removed)
            .icon(look::BIN)
            .disabled(none),
    );
    entries
}
fn window(d: Document) -> Vec<MenuEntry> {
    let l = d.layout;
    let panes = l.panes().into_iter().map(|pane| {
        let is_there = l.dock.with(|dock| dock.has(pane));
        item(l.icon(pane), pane.name(), move |_| l.show(pane)).selected(is_there)
    });
    let own = |home| {
        let own = l.own(home).into_iter();
        own.map(move |pane| item(l.icon(pane), pane.name(), move |_| l.show(pane)))
    };
    let own = own(Home::Mode).chain(own(Home::Screen));
    let more = [
        MenuEntry::separator(),
        MenuEntry::submenu("Layouts", None, layouts(d)).icon(look::LAYOUT),
    ];
    let own = std::iter::once(MenuEntry::separator()).chain(own);
    panes.chain(own).chain(more).collect()
}
fn help(_: Document) -> Vec<MenuEntry> {
    let k = keys("");
    let shortcuts = format!(
        "In the scene\n\
         Click, drag:  select one, select all in an area\n\
         Right-drag:  look around, and fly with W, A, S, D, Q, E\n\
         Middle-drag, wheel:  move along, go nearer\n\
         Alt-drag:  go around what is in the middle\n\
         W, E, R:  move, turn or size what is selected\n\
         {k} while pulling a handle:  in steps, or not\n\
         F:  show what is selected\n\n\
         Everywhere\n\
         {k}P:  play or stop\n\
         {k}Z, {k}D, {k}G:  undo, duplicate, group\n\
         F2, Del:  rename, delete\n\n\
         Panels\n\
         Drag a tab:  put the panel anywhere\n\
         Double-click a tab:  fill the window\n\
         Right-click a tab:  close it, or add others\n\n\
         Tabs at the top\n\
         {k}W:  close the file\n\n\
         Numbers\n\
         Drag a name:  change it, Shift for faster, Alt for finer"
    );
    vec![
        item(look::KEYS, "Shortcuts", move |cx| {
            Dialog::message(cx, "Shortcuts", &shortcuts);
        }),
        item(look::INFO, "About Astra Engine", |cx| {
            let text = format!("Version {}", env!("CARGO_PKG_VERSION"));
            Dialog::message(cx, "Astra Engine", &text);
        }),
    ]
}

/// The files that are open at the left, play, pause and one tick in the middle, and the layouts
/// at the right.
pub fn tools(document: Document) -> Element {
    let running = document.running;
    let play = colored(
        move || match running.get() {
            Running::No if document.waits.get() => (look::PLAY, Some(look::WAIT)),
            Running::No => (look::PLAY, Some(look::GO)),
            _ => (look::STOP, Some(look::HALT)),
        },
        "Play or stop",
        move |_| document.play(),
    );
    let pause = colored(
        move || {
            let on = running.get() == Running::Paused;
            (look::PAUSE, on.then_some(look::WAIT))
        },
        "Pause",
        move |_| document.pause(),
    );
    let step = button(look::STEP, "One tick on", move |_| document.step());
    let layout = button(look::LAYOUT, "Layouts", move |cx| {
        let entries = untrack(|| layouts(document));
        Dropdown::new(entries).open(cx);
    });
    let tools = Tools {
        document,
        text: TextCache::default(),
    };
    Element::new(tools).children([play, pause, step, layout, screens::tabs(document)])
}
struct Tools {
    document: Document,
    text: TextCache,
}
impl Widget for Tools {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(36.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let r = cx.rect();
        let (left, y) = (r.center().x - 46., r.center().y - 13.);
        for i in 0..3 {
            let place = Rect::from_xywh((left + 33. * i as f32).round(), y, 26., 26.);
            cx.place_child(i, place);
        }
        cx.place_child(3, Rect::from_xywh(r.max.x - 36., y, 26., 26.));
        cx.place_child(4, Rect::new(r.x(), r.y(), (left - 16.).max(r.x()), r.max.y));
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        cx.list().fill_rect(r, look::CARD);
        let middle = r.center();
        let running = self.document.running.get();
        let scripts = self.document.scripts.get();
        if running == Running::No {
            let about = match scripts {
                State::Building => Some(("Compiling scripts…", look::WAIT)),
                State::Wrong => Some(("Scripts have mistakes", look::HALT)),
                State::Ready(_) => Some(("New scripts are ready", look::GO)),
                State::Current => None,
            };
            if let Some((text, color)) = about {
                let room = [middle.x + 62., r.max.x - 50.];
                crate::rows::line(cx, &mut self.text, text, room, middle.y, color);
            }
        } else {
            let (text, color) = if running == Running::Paused {
                ("Paused", look::WAIT)
            } else {
                ("Playing", look::GO)
            };
            let room = [middle.x + 62., r.max.x - 50.];
            crate::rows::line(cx, &mut self.text, text, room, middle.y, color);
            // Nobody should wonder why the world moves.
            let line = Rect::new(r.x(), r.max.y - 2., r.max.x, r.max.y);
            cx.list().fill_rect(line, color);
        }
    }
}

/// What the keys do or what just happened at the left, and facts about the scene at the
/// right.
pub fn status(document: Document) -> Element {
    Element::new(Status {
        document,
        texts: Default::default(),
    })
}
struct Status {
    document: Document,
    texts: [TextCache; 14],
}
const HINTS: [(&str, &str); 6] = [
    ("Click", "Select"),
    ("Right-drag", "Look, fly with WASD"),
    ("Middle-drag", "Move"),
    ("Wheel", "Zoom"),
    ("W E R", "Move, turn, size"),
    ("F", "Show"),
];
const HELD: [(&str, &str); 6] = [
    ("Drag", "Use the brush"),
    ("⇧ Drag", "The opposite"),
    ("[ ]", "Smaller, larger"),
    ("Right-drag", "Look, fly with WASD"),
    ("Wheel", "Zoom"),
    ("Esc", "Back to selecting"),
];
impl Status {
    /// What the pointer and the keys do now.
    fn hints(&self) -> &'static [(&'static str, &'static str)] {
        if self.document.layout.front.get().is_some() {
            &[]
        } else if self.document.sight.held.with(Option::is_some) {
            &HELD
        } else {
            &HINTS
        }
    }
    fn facts(&self) -> String {
        let d = self.document;
        let count = d.scene().objects().len();
        let selected = d.selection.with(Vec::len);
        let selected = if selected == 0 {
            String::new()
        } else {
            format!("  ·  {selected} selected")
        };
        let saved = if d.is_changed() {
            "  ·  not saved"
        } else {
            ""
        };
        let things = if count == 1 { "object" } else { "objects" };
        format!("{count} {things}{selected}{saved}")
    }
}
impl Widget for Status {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(26.))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let style = look::text(0.92);
        let hints = self.hints();
        let [facts, texts @ ..] = &mut self.texts;
        let text = Self {
            document: self.document,
            texts: Default::default(),
        };
        let facts = facts.get_elided(cx.fonts(), &text.facts(), &style, r.width() * 0.6);
        let y = |height: f32| (r.center().y - height / 2.).round();
        let start = r.max.x - 12. - facts.size().width;
        let corner = Point::new(start.round(), y(facts.size().height));
        cx.list().text(corner, &facts, look::LABEL);
        let mut x = r.x() + 12.;
        if let Some(note) = self.document.note() {
            let room = (start - 20. - x).max(0.);
            let note = texts[0].get_elided(cx.fonts(), &note, &style, room);
            let corner = Point::new(x, y(note.size().height));
            cx.list().text(corner, &note, look::TITLE);
            return;
        }
        for (pair, &(key, does)) in texts.chunks_mut(2).zip(hints) {
            let [first, second] = pair else { return };
            let key = first.get(cx.fonts(), key, &style);
            let does = second.get(cx.fonts(), does, &style);
            let end = x + key.size().width + does.size().width + 6.;
            if end > start - 20. {
                return;
            }
            let y = y(key.size().height);
            cx.list().text(Point::new(x.round(), y), &key, look::LABEL);
            let next = x + key.size().width + 6.;
            cx.list()
                .text(Point::new(next.round(), y), &does, look::WIRE);
            x = end + 18.;
        }
    }
    fn label(&self) -> Option<String> {
        Some(untrack(|| {
            let note = self.document.note();
            note.unwrap_or_else(|| self.facts())
        }))
    }
}

/// Makes every menu, as opening them one after the other would.
#[cfg(test)]
pub fn open_all(d: Document) {
    for (name, build) in ALL {
        assert!(!build(d).is_empty(), "{name}");
    }
    assert!(!on_objects(d).is_empty());
}
