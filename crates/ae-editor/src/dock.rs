//! How the window is shared: panels in tabs, tabs next to and below each other, and every one of
//! them can be dragged to another place.

use crate::document::Document;
use crate::look::{self, Pictured};
use crate::panel::{Desk, Home, Panel};
use crate::parts::changing;
use crate::screens::Screen;
use astra::layout::{Align, Extent, SizeHint};
use astra::reactive::{Signal, batch, signal, untrack};
use astra::render::Border;
use astra::ui::{
    AccessItem, AccessState, ArrangeCx, Element, Event, EventCx, MeasureCx, PaintCx, Propagation,
    Role, Widget,
};
use astra::widgets::{Dropdown, Flex, MenuEntry, TextCache};
use astra::{CursorIcon, Point, PointerButton, Rect};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::rc::Rc;

/// Height of the bar with the tabs.
const BAR: f32 = 34.;
/// Before the name of the first tab, where the dots are, and around the others.
const FIRST: f32 = 38.;
const SIDE: f32 = 16.;
/// Between two panels, where they are made larger and smaller.
const GAP: f32 = 4.;
/// More splits inside of each other make no sense.
const DEEPEST: usize = 24;
/// The least size of a panel.
const LEAST: [f32; 2] = [170., BAR + 60.];

/// A panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pane {
    Hierarchy,
    Scene,
    Game,
    Inspector,
    Project,
    Console,
    Gems,
    Controls,
    /// One that a gem has brought along, by its name.
    Own(&'static str),
}
impl Serialize for Pane {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(self.name())
    }
}
impl<'de> Deserialize<'de> for Pane {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let name = String::deserialize(from)?;
        let own = Self::ALL.into_iter().find(|p| p.name() == name);
        // Its gem may be gone, which `Layout::restore` finds out. This is done once for each
        // name of a layout that is read.
        Ok(own.unwrap_or_else(|| Self::Own(name.leak())))
    }
}
impl Pane {
    pub const ALL: [Self; 8] = [
        Self::Hierarchy,
        Self::Scene,
        Self::Game,
        Self::Inspector,
        Self::Project,
        Self::Console,
        Self::Gems,
        Self::Controls,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Hierarchy => "Hierarchy",
            Self::Scene => "Scene",
            Self::Game => "Game",
            Self::Inspector => "Inspector",
            Self::Project => "Project",
            Self::Console => "Console",
            Self::Gems => "Gems",
            Self::Controls => "Controls",
            Self::Own(name) => name,
        }
    }
    fn icon(self) -> look::Icon {
        match self {
            Self::Hierarchy => look::TREE,
            Self::Scene => look::SCENE,
            Self::Game => look::GAME,
            Self::Inspector => look::SETTINGS,
            Self::Project => look::FOLDER,
            Self::Console => look::CONSOLE,
            Self::Gems => look::PART,
            Self::Controls => look::KEYS,
            Self::Own(_) => look::PART,
        }
    }
}

/// Where a tab is dropped on others.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Among the tabs, before this one.
    Tabs(usize),
    Left,
    Right,
    Top,
    Bottom,
}

/// Panels that share a rectangle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Dock {
    /// One of them is seen, and the others are tabs.
    Tabs { panes: Vec<Pane>, on: usize },
    /// Two parts next to each other, or one below the other.
    Split {
        down: bool,
        /// How much the first one gets.
        share: f32,
        parts: Box<[Dock; 2]>,
    },
}

/// Tabs and where they are.
#[derive(Clone, Debug, PartialEq)]
pub struct Stack {
    pub panes: Vec<Pane>,
    pub on: usize,
    pub rect: Rect,
}
/// Something between two parts that can be dragged.
#[derive(Clone, Debug, PartialEq)]
struct Grip {
    /// The way to the split, by first and second parts.
    path: Vec<usize>,
    down: bool,
    rect: Rect,
    whole: Rect,
}

impl Dock {
    fn tabs(panes: &[Pane]) -> Self {
        Self::Tabs {
            panes: panes.into(),
            on: 0,
        }
    }
    fn split(down: bool, share: f32, first: Self, second: Self) -> Self {
        Self::Split {
            down,
            share,
            parts: Box::new([first, second]),
        }
    }

    /// The arrangements that one can choose from. The first is that of a new window.
    pub fn presets() -> [(&'static str, Self); 4] {
        use Pane::*;
        let below = || Self::tabs(&[Project, Console, Gems, Controls]);
        let views = || Self::tabs(&[Scene, Game]);
        let one = Self::tabs;
        let default = Self::split(
            false,
            0.77,
            Self::split(
                true,
                0.66,
                Self::split(false, 0.245, one(&[Hierarchy]), views()),
                below(),
            ),
            one(&[Inspector]),
        );
        let both = Self::split(
            false,
            0.5,
            Self::split(true, 0.5, one(&[Scene]), one(&[Game])),
            Self::split(
                false,
                0.5,
                Self::split(true, 0.55, one(&[Hierarchy]), below()),
                one(&[Inspector]),
            ),
        );
        let tall = Self::split(
            false,
            0.54,
            views(),
            Self::split(
                false,
                0.45,
                Self::split(true, 0.5, one(&[Hierarchy]), below()),
                one(&[Inspector]),
            ),
        );
        let wide = Self::split(
            false,
            0.75,
            Self::split(
                true,
                0.62,
                views(),
                Self::split(false, 0.35, one(&[Hierarchy]), below()),
            ),
            one(&[Inspector]),
        );
        [
            ("Default", default),
            ("2 by 3", both),
            ("Tall", tall),
            ("Wide", wide),
        ]
    }

    /// Whether a file that was read can be used: every panel once at most, and no empty part.
    pub fn is_sound(&self) -> bool {
        fn walk(dock: &Dock, seen: &mut Vec<Pane>, depth: usize) -> bool {
            match dock {
                _ if depth > DEEPEST => false,
                Dock::Tabs { panes, on } => {
                    panes.iter().all(|p| {
                        let new = !seen.contains(p);
                        seen.push(*p);
                        new
                    }) && *on < panes.len()
                }
                Dock::Split { share, parts, .. } => {
                    (0. ..=1.).contains(share) && parts.iter().all(|p| walk(p, seen, depth + 1))
                }
            }
        }
        walk(self, &mut vec![], 0)
    }

    fn walk(&self, r: Rect, path: &mut Vec<usize>, stacks: &mut Vec<Stack>, grips: &mut Vec<Grip>) {
        match self {
            Self::Tabs { panes, on } => stacks.push(Stack {
                panes: panes.clone(),
                on: *on,
                rect: r,
            }),
            Self::Split { down, share, parts } => {
                let [low, high] = if *down {
                    [r.y(), r.max.y]
                } else {
                    [r.x(), r.max.x]
                };
                let least = LEAST[usize::from(*down)].min((high - low) / 2.);
                let at = low + (high - low) * share;
                let at = at.clamp(low + least, high - least).round();
                let (a, b) = (at - GAP / 2., at + GAP / 2.);
                let cut = |from: f32, to: f32| {
                    if *down {
                        Rect::new(r.x(), from, r.max.x, to.max(from))
                    } else {
                        Rect::new(from, r.y(), to.max(from), r.max.y)
                    }
                };
                grips.push(Grip {
                    path: path.clone(),
                    down: *down,
                    rect: cut(a, b),
                    whole: r,
                });
                for (i, part) in [cut(low, a), cut(b, high)].into_iter().enumerate() {
                    path.push(i);
                    parts[i].walk(part, path, stacks, grips);
                    path.pop();
                }
            }
        }
    }
    /// Where all tabs are in a rectangle.
    pub fn stacks(&self, r: Rect) -> Vec<Stack> {
        let mut stacks = vec![];
        self.walk(r, &mut vec![], &mut stacks, &mut vec![]);
        stacks
    }
    fn grips(&self, r: Rect) -> Vec<Grip> {
        let mut grips = vec![];
        self.walk(r, &mut vec![], &mut vec![], &mut grips);
        grips
    }
    fn set_share(&mut self, path: &[usize], new: f32) {
        if let Self::Split { share, parts, .. } = self {
            match path {
                [] => *share = new.clamp(0., 1.),
                [first, rest @ ..] => parts[*first].set_share(rest, new),
            }
        }
    }
    pub fn has(&self, pane: Pane) -> bool {
        match self {
            Self::Tabs { panes, .. } => panes.contains(&pane),
            Self::Split { parts, .. } => parts.iter().any(|p| p.has(pane)),
        }
    }
    /// Whether a panel is in front.
    #[cfg(test)]
    fn shows(&self, pane: Pane) -> bool {
        match self {
            Self::Tabs { panes, on } => panes.get(*on) == Some(&pane),
            Self::Split { parts, .. } => parts.iter().any(|p| p.shows(pane)),
        }
    }
    /// A panel that is not one of these.
    fn first_but(&self, there: &[Pane]) -> Option<Pane> {
        match self {
            Self::Tabs { panes, .. } => panes.iter().find(|p| !there.contains(p)).copied(),
            Self::Split { parts, .. } => parts.iter().find_map(|p| p.first_but(there)),
        }
    }
    /// The tabs that a panel is among.
    fn around(&mut self, pane: Pane) -> Option<&mut Self> {
        if let Self::Tabs { panes, .. } = &self {
            return panes.contains(&pane).then_some(self);
        }
        let Self::Split { parts, .. } = self else {
            return None;
        };
        parts.iter_mut().find_map(|p| p.around(pane))
    }
    /// Brings a panel to the front, and back into the window if it was closed.
    pub fn show(&mut self, pane: Pane) {
        if let Some(Self::Tabs { panes, on }) = self.around(pane) {
            *on = panes.iter().position(|p| *p == pane).unwrap_or(0);
            return;
        }
        // Where it is at first, or else with whatever there is.
        let friends = match pane {
            Pane::Scene | Pane::Game | Pane::Own(_) => [Pane::Scene, Pane::Game, Pane::Project],
            Pane::Hierarchy | Pane::Inspector => [Pane::Hierarchy, Pane::Inspector, Pane::Scene],
            _ => [Pane::Project, Pane::Console, Pane::Gems],
        };
        let friend = friends.into_iter().chain(Pane::ALL).find(|p| self.has(*p));
        match friend {
            Some(friend) => self.insert(pane, friend, Side::Tabs(usize::MAX)),
            None => *self = Self::tabs(&[pane]),
        }
    }
    /// Closes a panel. What is next to it takes its place. The last one stays.
    pub fn close(&mut self, pane: Pane) -> bool {
        match self {
            Self::Tabs { panes, on } => {
                let Some(i) = panes.iter().position(|p| *p == pane) else {
                    return false;
                };
                if panes.len() == 1 {
                    return false;
                }
                panes.remove(i);
                if *on > i || *on == panes.len() {
                    *on -= 1;
                }
                true
            }
            Self::Split { parts, .. } => {
                for i in 0..2 {
                    let alone =
                        matches!(&parts[i], Self::Tabs { panes, .. } if panes[..] == [pane]);
                    if alone {
                        let other = std::mem::replace(&mut parts[1 - i], Self::tabs(&[]));
                        *self = other;
                        return true;
                    }
                    if parts[i].close(pane) {
                        return true;
                    }
                }
                false
            }
        }
    }
    /// Puts a panel that is not there next to another one.
    fn insert(&mut self, pane: Pane, beside: Pane, side: Side) {
        let Some(place) = self.around(beside) else {
            return;
        };
        if let (Side::Tabs(i), Self::Tabs { panes, on }) = (side, &mut *place) {
            let i = i.min(panes.len());
            panes.insert(i, pane);
            *on = i;
            return;
        }
        let old = std::mem::replace(place, Self::tabs(&[]));
        let new = Self::tabs(&[pane]);
        let down = matches!(side, Side::Top | Side::Bottom);
        *place = if matches!(side, Side::Left | Side::Top) {
            Self::split(down, 0.4, new, old)
        } else {
            Self::split(down, 0.6, old, new)
        };
    }
    /// Moves a panel to the tabs of another one, or to one of their sides.
    pub fn put(&mut self, pane: Pane, onto: Pane, side: Side) {
        let Some(Self::Tabs { panes, .. }) = self.around(onto) else {
            return;
        };
        let from = panes.iter().position(|p| *p == pane);
        // It has to stand next to something that stays.
        let Some(beside) = panes.iter().copied().find(|p| *p != pane) else {
            return;
        };
        let side = match (side, from) {
            // Its own place closes when it is taken out.
            (Side::Tabs(to), Some(from)) if to > from => Side::Tabs(to - 1),
            _ => side,
        };
        if self.close(pane) || !self.has(pane) {
            self.insert(pane, beside, side);
        }
    }
}

/// How the window is arranged. It belongs to the person, not to the scene.
#[derive(Clone, Copy)]
pub struct Layout {
    pub dock: Signal<Dock>,
    /// The panel that fills the window.
    pub full: Signal<Option<Pane>>,
    /// The tab that is dragged.
    pub drag: Signal<Option<Dragged>>,
    /// Arrangements that somebody has given a name.
    pub saved: Signal<Vec<(String, Dock)>>,
    /// How the files of the project are listed.
    pub files: Signal<Listing>,
    /// The panels of gems.
    own: Signal<Rc<[Panel]>>,
    /// The files that are open in them, by the names of the panels.
    pub opened: Signal<BTreeMap<String, String>>,
    /// What has a tab beside the scene.
    pub screens: Signal<Vec<Screen>>,
    /// Which of them is seen in place of the scene and its panels.
    pub front: Signal<Option<usize>>,
    /// The mode of the scene that is on.
    pub mode: Signal<Option<&'static str>>,
}
/// How files are listed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Listing {
    pub rows: bool,
    /// The size of tiles.
    pub zoom: f32,
}
impl Listing {
    pub const ZOOM: [f32; 2] = [0.7, 2.4];
}
impl Default for Listing {
    fn default() -> Self {
        Self {
            rows: false,
            zoom: 1.,
        }
    }
}
/// What is there the next time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    dock: Dock,
    saved: Vec<(String, Dock)>,
    #[serde(default)]
    files: Listing,
    #[serde(default)]
    opened: BTreeMap<String, String>,
    #[serde(default)]
    screens: Vec<Screen>,
    #[serde(default)]
    front: Option<usize>,
}
impl Layout {
    pub fn kept(self) -> Kept {
        Kept {
            dock: self.dock.get(),
            saved: self.saved.get(),
            files: self.files.get(),
            opened: self.opened.get(),
            screens: self.screens.get(),
            front: self.front.get(),
        }
    }
    /// Arranges everything as it was. What makes no sense is left out.
    pub fn restore(self, kept: Kept) {
        let there = self.panes();
        // Without panels whose gems are gone.
        let left = |mut dock: Dock| {
            while let Some(gone) = dock.first_but(&there) {
                if !dock.close(gone) {
                    return None;
                }
            }
            Some(dock)
        };
        if kept.dock.is_sound()
            && let Some(dock) = left(kept.dock)
        {
            self.dock.set(dock);
        }
        self.opened.set(kept.opened);
        let front = kept.front.and_then(|i| kept.screens.get(i)).cloned();
        let mut screens = kept.screens;
        screens.retain(|s| self.home(&s.panel) == Some(Home::Screen));
        self.front
            .set(front.and_then(|front| screens.iter().position(|s| *s == front)));
        self.screens.set(screens);
        let [least, most] = Listing::ZOOM;
        let zoom = kept.files.zoom.clamp(least, most);
        self.files.set(Listing { zoom, ..kept.files });
        let saved = kept.saved.into_iter();
        let saved = saved.filter(|(_, dock)| dock.is_sound());
        let saved = saved.filter_map(|(name, dock)| Some((name, left(dock)?)));
        self.saved.set(saved.collect());
    }
    pub fn new(dock: Dock, own: &[Panel]) -> Self {
        Self {
            own: signal(own.into()),
            opened: signal(BTreeMap::new()),
            screens: signal(vec![]),
            front: signal(None),
            mode: signal(None),
            dock: signal(dock),
            full: signal(None),
            drag: signal(None),
            saved: signal(vec![]),
            files: signal(Listing::default()),
        }
    }
    /// Every panel that can be a tab among others.
    pub fn panes(self) -> Vec<Pane> {
        Pane::ALL.into_iter().chain(self.own(Home::Dock)).collect()
    }
    /// The panels of gems that are seen in the same way.
    pub fn own(self, home: Home) -> Vec<Pane> {
        let own = self.own.get_untracked();
        let own = own.iter().filter(|p| p.home == home);
        own.map(|p| Pane::Own(p.name)).collect()
    }
    /// The modes with a button above the scene.
    pub fn modes(self) -> Vec<Pane> {
        let own = self.own.get_untracked();
        let own = own
            .iter()
            .filter(|p| p.home == Home::Mode && p.part.is_none());
        own.map(|p| Pane::Own(p.name)).collect()
    }
    /// The mode for a kind of part.
    pub fn mode_of(self, part: &str) -> Option<Pane> {
        let own = self.own.get_untracked();
        let own = own.iter().find(|p| p.part == Some(part));
        own.map(|p| Pane::Own(p.name))
    }
    fn home(self, name: &str) -> Option<Home> {
        let own = self.own.get_untracked();
        own.iter().find(|p| p.name == name).map(|p| p.home)
    }
    /// The icon of a panel of a gem.
    pub fn icon_of(self, name: &str) -> look::Icon {
        let own = self.own.get_untracked();
        let own = own.iter().find(|p| p.name == name);
        own.map_or(look::PART, |p| p.icon)
    }
    /// Says which file is open in a panel of a gem.
    pub fn set_file(self, name: &'static str, path: Option<&str>) {
        self.opened.update(|all| {
            match path {
                Some(path) => all.insert(name.into(), path.into()),
                None => all.remove(name),
            };
        });
        if self.home(name) != Some(Home::Screen) {
            return;
        }
        let is = |s: &Screen| s.panel == name;
        self.screens.update(|all| {
            if path.is_some() && all.iter().any(|s| is(s) && s.file.as_deref() == path) {
                return;
            }
            let file = path.map(str::to_owned);
            // One without a file waits for this.
            match all.iter_mut().find(|s| is(s) && s.file.is_none()) {
                Some(screen) => screen.file = file,
                None if file.is_some() => all.push(Screen {
                    panel: name.into(),
                    file,
                }),
                None => {}
            }
        });
    }
    /// Shows a screen, or the scene.
    pub fn go_to(self, screen: Option<usize>) {
        let found = screen.and_then(|i| self.screens.get_untracked().get(i).cloned());
        batch(|| {
            if let Some(Screen { panel, file }) = found {
                self.opened.update(|all| {
                    match file {
                        Some(file) => all.insert(panel, file),
                        None => all.remove(&panel),
                    };
                });
            }
            self.front.set_if_changed(screen);
        });
    }
    /// Closes the tab of a screen.
    pub fn leave(self, screen: usize) {
        let front = self.front.get_untracked();
        batch(|| {
            self.screens.update(|all| {
                all.remove(screen);
            });
            let left = self.screens.get_untracked().len();
            match front {
                Some(front) if front == screen => {
                    self.go_to((left > 0).then(|| screen.min(left - 1)));
                }
                Some(front) if front > screen => self.front.set(Some(front - 1)),
                _ => {}
            }
        });
    }
    pub fn icon(self, pane: Pane) -> look::Icon {
        let own = self.own.get_untracked();
        let own = own.iter().find(|p| Pane::Own(p.name) == pane);
        own.map_or_else(|| pane.icon(), |p| p.icon)
    }
    /// What is in a panel of a gem.
    pub fn body(self, document: Document, name: &'static str) -> Option<Element> {
        let own = self.own.get_untracked();
        let own = own.iter().find(|p| p.name == name)?;
        Some((own.body)(Desk { document, name }))
    }
    /// The panel of a gem in which a file is opened.
    pub fn opener(self, path: &str) -> Option<&'static str> {
        let ending = std::path::Path::new(path).extension()?.to_str()?;
        let own = self.own.get_untracked();
        let is = |p: &&Panel| p.opens.iter().any(|e| e.eq_ignore_ascii_case(ending));
        own.iter().find(is).map(|p| p.name)
    }
    pub fn show(self, pane: Pane) {
        if let Pane::Own(name) = pane {
            match self.home(name) {
                Some(Home::Screen) => return self.show_screen(name),
                Some(Home::Mode) => {
                    self.show(Pane::Scene);
                    return self.mode.set_if_changed(Some(name));
                }
                _ => {}
            }
        }
        if self.full.get_untracked().is_some_and(|f| f != pane) {
            self.full.set(None);
        }
        self.front.set_if_changed(None);
        self.dock.update(|d| d.show(pane));
    }
    /// Shows the file that is open in a panel, or the panel without one.
    fn show_screen(self, name: &str) {
        let file = self.opened.get_untracked().get(name).cloned();
        let screen = Screen {
            panel: name.into(),
            file,
        };
        let all = self.screens.get_untracked();
        let at = all.iter().position(|s| *s == screen).unwrap_or_else(|| {
            self.screens.update(|all| all.push(screen.clone()));
            self.screens.get_untracked().len() - 1
        });
        self.go_to(Some(at));
    }
    /// The panel that is seen in place of the scene.
    fn screen(self) -> Option<Pane> {
        let front = self.front.get()?;
        let name = self
            .screens
            .with(|all| all.get(front).map(|s| s.panel.clone()))?;
        let all = self.own(Home::Screen);
        all.into_iter().find(|p| p.name() == name)
    }
    pub fn fill(self, pane: Pane) {
        self.full
            .update(|full| *full = full.is_none().then_some(pane));
    }
    fn stacks(self, r: Rect) -> Vec<Stack> {
        if self.screen().is_some() {
            return vec![];
        }
        if let Some(full) = self.full.get() {
            return vec![Stack {
                panes: vec![full],
                on: 0,
                rect: r,
            }];
        }
        self.dock.with(|d| d.stacks(r))
    }
}

/// What the pointer holds.
enum Held {
    Grip(Grip),
    /// A tab, where it was taken, and whether it has been dragged away from there.
    Tab(Pane, Point, bool),
}

/// All panels with their tabs.
pub struct DockView {
    layout: Layout,
    held: Option<Held>,
    pointer: Point,
    panes: Vec<Pane>,
    titles: Vec<TextCache>,
}
impl DockView {
    /// `body` makes a panel, and `buttons` what stands at the right of its tabs.
    pub fn element(
        document: Document,
        body: impl Fn(Pane) -> Element,
        buttons: impl Fn(Pane) -> Vec<Element>,
    ) -> Element {
        let layout = document.layout;
        let mut panes = layout.panes();
        panes.extend(layout.own(Home::Screen));
        let bodies: Vec<_> = panes.iter().map(|p| body(*p).clip(true)).collect();
        let rows = panes.iter().map(|&pane| {
            let icon = move || {
                let full = layout.full.get() == Some(pane);
                (if full { look::SMALL } else { look::FULL }, false)
            };
            let fill = changing(
                icon,
                "Fill the window  ·  double-click the tab",
                move |_| {
                    layout.fill(pane);
                },
            );
            Flex::row()
                .spacing(4.)
                .cross_align(Align::Center)
                .with(buttons(pane).into_iter().chain([fill]))
        });
        let rows: Vec<_> = rows.collect();
        let view = Self {
            layout,
            held: None,
            pointer: Point::ZERO,
            titles: panes.iter().map(|_| TextCache::default()).collect(),
            panes,
        };
        Element::new(view).children(bodies).children(rows)
    }
    fn tabs(stack: &Stack) -> Vec<Rect> {
        let r = stack.rect;
        let mut x = r.x();
        let wide = |(i, pane): (usize, &Pane)| {
            let around = if i == 0 { FIRST + SIDE } else { 2. * SIDE };
            around + look::panel_width(pane.name())
        };
        let wide: Vec<f32> = stack.panes.iter().enumerate().map(wide).collect();
        // They get narrower rather than being cut off.
        let less = (r.width() / wide.iter().sum::<f32>().max(1.)).min(1.);
        wide.into_iter()
            .map(|w| {
                let tab = Rect::from_xywh(x, r.y(), w * less, BAR.min(r.height()));
                x += w * less;
                tab
            })
            .collect()
    }
    /// The tab at a place.
    fn tab_at(stacks: &[Stack], p: Point) -> Option<Pane> {
        stacks.iter().find_map(|stack| {
            let i = Self::tabs(stack).iter().position(|t| t.contains(p))?;
            Some(stack.panes[i])
        })
    }
    /// Where a tab goes that is dropped at a place, and what it would cover.
    fn target(stacks: &[Stack], p: Point, pane: Pane) -> Option<(Pane, Side, Rect)> {
        let stack = stacks.iter().find(|s| s.rect.contains(p))?;
        let r = stack.rect;
        if stack.panes == [pane] {
            return None;
        }
        let onto = stack.panes[0];
        if p.y < r.y() + BAR {
            let tabs = Self::tabs(stack);
            let i = tabs.iter().take_while(|t| t.center().x < p.x).count();
            let x = tabs.get(i).map_or(tabs[tabs.len() - 1].max.x, |t| t.x());
            let line = Rect::from_xywh(x - 1., r.y() + 4., 2., BAR - 8.);
            return Some((onto, Side::Tabs(i), line));
        }
        let (x, y) = ((p.x - r.x()) / r.width(), (p.y - r.y()) / r.height());
        let sides = [
            (x, Side::Left),
            (1. - x, Side::Right),
            (y, Side::Top),
            (1. - y, Side::Bottom),
        ];
        let near = sides.into_iter().min_by(|a, b| a.0.total_cmp(&b.0))?;
        let (wide, high) = (r.width() * 0.4, r.height() * 0.4);
        Some(match near {
            (far, _) if far > 0.3 => (onto, Side::Tabs(stack.panes.len()), r),
            (_, side @ Side::Left) => (onto, side, Rect::from_xywh(r.x(), r.y(), wide, r.height())),
            (_, side @ Side::Right) => {
                let area = Rect::new(r.max.x - wide, r.y(), r.max.x, r.max.y);
                (onto, side, area)
            }
            (_, side @ Side::Top) => (onto, side, Rect::from_xywh(r.x(), r.y(), r.width(), high)),
            (_, side) => (
                onto,
                side,
                Rect::new(r.x(), r.max.y - high, r.max.x, r.max.y),
            ),
        })
    }
    fn menu(&self, cx: &mut EventCx<'_>, pane: Pane) {
        let layout = self.layout;
        let dock = layout.dock.get_untracked();
        let missing = layout.panes().into_iter().filter(|p| !dock.has(*p));
        let missing: Vec<MenuEntry> = missing
            .map(|new| {
                MenuEntry::item(new.name(), None, move |_| {
                    layout.dock.update(|d| {
                        d.show(new);
                        d.put(new, pane, Side::Tabs(usize::MAX));
                    });
                })
                .icon(layout.icon(new))
            })
            .collect();
        let alone = dock.stacks(Rect::ZERO).iter().all(|s| s.panes == [pane]);
        let is_full = layout.full.get_untracked().is_some();
        let fill = if is_full {
            "Back to all panels"
        } else {
            "Fill the window"
        };
        let none = missing.is_empty();
        let entries = vec![
            MenuEntry::item(fill, None, move |_| layout.fill(pane)).icon(look::FULL),
            MenuEntry::item("Close", None, move |_| {
                layout.full.set(None);
                layout.dock.update(|d| {
                    d.close(pane);
                });
            })
            .icon(look::CLOSE)
            .disabled(alone),
            MenuEntry::separator(),
            MenuEntry::submenu("Add a tab", None, missing)
                .icon(look::ADD)
                .disabled(none),
        ];
        let at = cx.pointer().unwrap_or(self.pointer);
        Dropdown::new(entries).open_at(cx, Rect::from_xywh(at.x, at.y, 0., 0.));
    }
}
impl Widget for DockView {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(0., 0.))
    }
    fn arrange(&mut self, cx: &mut ArrangeCx<'_>) {
        let stacks = self.layout.stacks(cx.rect());
        let screen = self.layout.screen();
        for (i, &pane) in self.panes.iter().enumerate() {
            let row = self.panes.len() + i;
            if screen == Some(pane) {
                cx.place_child(i, cx.rect());
                cx.place_child(row, Rect::ZERO);
                continue;
            }
            let stack = stacks.iter().find(|s| s.panes[s.on] == pane);
            let Some(stack) = stack.filter(|s| !s.rect.is_empty()) else {
                cx.place_child(i, Rect::ZERO);
                cx.place_child(row, Rect::ZERO);
                continue;
            };
            let r = stack.rect;
            let top = (r.y() + BAR).min(r.max.y);
            cx.place_child(i, Rect::new(r.x(), top, r.max.x, r.max.y));
            let wide = cx.child_hints()[row].preferred().width;
            let end = Self::tabs(stack).last().map_or(r.x(), |t| t.max.x);
            let left = r.max.x - wide - 8.;
            let buttons = if left < end {
                Rect::ZERO
            } else {
                Rect::new(left, r.y(), r.max.x, top)
            };
            cx.place_child(row, buttons);
        }
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let area = cx.rect();
        cx.list().fill_rect(area, look::CARD);
        for stack in self.layout.stacks(area) {
            let r = stack.rect;
            cx.list().fill_rect(r, look::BAR);
            for (i, tab) in Self::tabs(&stack).into_iter().enumerate() {
                let on = i == stack.on;
                if on {
                    cx.list().fill_rect(tab, look::CANVAS);
                }
                let ink = if on { look::TITLE } else { look::LABEL };
                let pane = stack.panes[i];
                let left = tab.x() + if i == 0 { FIRST.min(tab.width()) } else { SIDE };
                let room = (tab.max.x - 6. - left).max(0.);
                let own = self.panes.iter().position(|p| *p == pane);
                let Some(title) = own.map(|i| &mut self.titles[i]) else {
                    continue;
                };
                let title = title.get_elided(cx.fonts(), pane.name(), &look::panel(), room);
                let y = (tab.center().y - title.size().height / 2.).round();
                cx.list().text(Point::new(left.round(), y), &title, ink);
            }
            for i in 0..8_u8 {
                let (x, y) = (f32::from(i % 2) * 7., f32::from(i / 2) * 5.);
                let dot = Rect::from_xywh(r.x() + 8. + x, r.y() + 8. + y, 2.5, 2.5);
                cx.list().fill_rect(dot, look::WIRE);
            }
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let r = cx.rect();
        let layout = self.layout;
        let (stacks, grips) = untrack(|| {
            let is_covered = layout.full.get().is_some() || layout.screen().is_some();
            let grips = if is_covered {
                vec![]
            } else {
                layout.dock.with(|d| d.grips(r))
            };
            (layout.stacks(r), grips)
        });
        let shape = |grip: &Grip| {
            if grip.down {
                CursorIcon::ResizeVertical
            } else {
                CursorIcon::ResizeHorizontal
            }
        };
        match event {
            Event::PointerDown {
                position,
                button,
                clicks,
            } => {
                self.pointer = *position;
                let primary = *button == PointerButton::Primary;
                if let Some(grip) = grips.into_iter().find(|g| g.rect.contains(*position)) {
                    if primary {
                        self.held = Some(Held::Grip(grip));
                    }
                    return Propagation::Stop;
                }
                let Some(pane) = Self::tab_at(&stacks, *position) else {
                    return Propagation::Continue;
                };
                match button {
                    PointerButton::Primary if *clicks == 2 => layout.fill(pane),
                    PointerButton::Primary => {
                        if layout.full.get_untracked().is_none() {
                            layout.dock.update(|d| d.show(pane));
                            self.held = Some(Held::Tab(pane, *position, false));
                        }
                    }
                    PointerButton::Secondary => self.menu(cx, pane),
                    _ => return Propagation::Continue,
                }
            }
            Event::PointerMove { position } => {
                self.pointer = *position;
                match &mut self.held {
                    Some(Held::Grip(grip)) => {
                        let w = grip.whole;
                        let share = if grip.down {
                            (position.y - w.y()) / w.height().max(1.)
                        } else {
                            (position.x - w.x()) / w.width().max(1.)
                        };
                        layout.dock.update(|d| d.set_share(&grip.path, share));
                        cx.set_cursor(shape(grip));
                    }
                    Some(Held::Tab(pane, from, away)) => {
                        let by = *position - *from;
                        *away |= by.x.hypot(by.y) > 8.;
                        if *away {
                            cx.set_cursor(CursorIcon::Grabbing);
                            let target = Self::target(&stacks, *position, *pane);
                            layout.drag.set(Some((*pane, *position, target)));
                        }
                    }
                    None => match grips.iter().find(|g| g.rect.contains(*position)) {
                        Some(grip) => cx.set_cursor(shape(grip)),
                        None => return Propagation::Continue,
                    },
                }
            }
            Event::PointerUp { position, .. } => {
                match self.held.take() {
                    Some(Held::Tab(pane, _, true)) => {
                        if let Some((onto, side, _)) = Self::target(&stacks, *position, pane) {
                            layout.dock.update(|d| d.put(pane, onto, side));
                        }
                        layout.drag.set(None);
                    }
                    Some(_) => {}
                    None => return Propagation::Continue,
                }
                cx.set_cursor(CursorIcon::Default);
            }
            Event::WindowFocusLost if self.held.is_some() => {
                self.held = None;
                layout.drag.set(None);
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn role(&self) -> Role {
        Role::TabList
    }
    fn label(&self) -> Option<String> {
        Some("Panels".into())
    }
    fn access_items(&self, rect: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        let stacks = untrack(|| self.layout.stacks(rect));
        let items = stacks.iter().flat_map(|stack| {
            let tabs = Self::tabs(stack).into_iter().enumerate();
            tabs.map(|(i, rect)| AccessItem {
                role: Role::Tab,
                label: stack.panes[i].name().into(),
                state: AccessState {
                    selected: Some(i == stack.on),
                    ..Default::default()
                },
                rect,
                ..Default::default()
            })
        });
        items.collect()
    }
}

/// A tab that is dragged: which, where the pointer is, and where it would go.
pub type Dragged = (Pane, Point, Option<(Pane, Side, Rect)>);
/// Draws where a tab would go, over everything else.
pub fn paint_drag(cx: &mut PaintCx<'_>, text: &mut TextCache, (pane, at, target): Dragged) {
    if let Some((_, _, area)) = target {
        cx.list()
            .fill_rounded_rect(area, 3., look::SELECTED.fade(0.25));
        let edge = Border::new(1.5, look::SELECTED);
        cx.list().stroke_rounded_rect(area, 3., edge);
    }
    ghost(cx, text, pane.name(), at);
}
/// A small card with a name beside the pointer.
pub fn ghost(cx: &mut PaintCx<'_>, text: &mut TextCache, name: &str, at: Point) {
    let text = text.get(cx.fonts(), name, &look::panel());
    let size = text.size();
    let card = Rect::from_xywh(at.x + 12., at.y + 10., size.width + 20., 26.);
    cx.list().fill_rounded_rect(card, 5., look::CARD);
    let edge = Border::new(1., look::WIRE);
    cx.list().stroke_rounded_rect(card, 5., edge);
    let y = (card.center().y - size.height / 2.).round();
    cx.list()
        .text(Point::new(card.x() + 10., y), &text, look::TITLE);
}

#[cfg(test)]
mod tests {
    use super::*;

    const R: Rect = Rect::new(0., 0., 1600., 900.);

    fn panes(dock: &Dock) -> Vec<Vec<Pane>> {
        dock.stacks(R).into_iter().map(|s| s.panes).collect()
    }

    #[test]
    fn every_arrangement_has_every_panel() {
        for (name, dock) in Dock::presets() {
            assert!(dock.is_sound(), "{name}");
            assert!(Pane::ALL.iter().all(|p| dock.has(*p)), "{name}");
            for stack in dock.stacks(R) {
                assert!(
                    stack.rect.width() > 200. && stack.rect.height() > 200.,
                    "{name}"
                );
            }
            // A tiny window breaks nothing.
            for size in [0., 10., 100.] {
                let tiny = dock.stacks(Rect::from_xywh(0., 0., size, size));
                assert!(tiny.iter().all(|s| s.rect.width() >= 0.));
            }
        }
    }

    #[test]
    fn panels_of_gems_are_kept_and_go_with_their_gems() {
        let scope = astra::reactive::Scope::new();
        scope.run(|| {
            let make = |_: Desk| astra::widgets::Flex::row().with([]);
            let own = [Panel::new("Tides", look::EFFECT, make).opens(&["tide"])];
            let [(_, first), ..] = Dock::presets();
            let layout = Layout::new(first.clone(), &own);
            let tides = Pane::Own("Tides");
            assert_eq!(layout.opener("seas/north.TIDE"), Some("Tides"));
            layout.show(tides);
            assert!(layout.dock.get().has(tides));
            let text = serde_json::to_string(&layout.kept()).unwrap();
            let kept = || serde_json::from_str(&text).unwrap();
            let again = Layout::new(first.clone(), &own);
            again.restore(kept());
            assert!(again.dock.get().has(tides));
            let without = Layout::new(first.clone(), &[]);
            without.restore(kept());
            let dock = without.dock.get();
            assert!(!dock.has(tides) && dock.has(Pane::Scene) && dock.has(Pane::Game));
        });
        scope.dispose();
    }

    #[test]
    fn files_get_tabs_beside_the_scene() {
        let scope = astra::reactive::Scope::new();
        scope.run(|| {
            let make = |_: Desk| astra::widgets::Flex::row().with([]);
            let panel = |name| Panel::new(name, look::EFFECT, make);
            let own = [panel("Tides").own_screen(), panel("Dig").mode()];
            let [(_, first), ..] = Dock::presets();
            let layout = Layout::new(first.clone(), &own);
            let open = |file| {
                layout.set_file("Tides", Some(file));
                layout.show(Pane::Own("Tides"));
            };
            let seen = || {
                let front = layout.front.get()?;
                Some(layout.screens.get()[front].title())
            };
            // Without a file, and then the first one takes its place.
            layout.show(Pane::Own("Tides"));
            assert_eq!(seen().as_deref(), Some("Tides"));
            open("seas/north.tide");
            open("seas/south.tide");
            open("seas/north.tide");
            assert_eq!(layout.screens.get().len(), 2);
            assert_eq!(seen().as_deref(), Some("north"));
            assert!(layout.stacks(R).is_empty() && layout.dock.get() == first);
            // They are there the next time, but not without the gem.
            let text = serde_json::to_string(&layout.kept()).unwrap();
            let kept = || serde_json::from_str(&text).unwrap();
            let again = Layout::new(first.clone(), &own);
            again.restore(kept());
            assert_eq!(again.kept(), layout.kept());
            let without = Layout::new(first.clone(), &[]);
            without.restore(kept());
            assert!(without.screens.get().is_empty() && without.front.get().is_none());
            // Another tab brings its file along, also when one is closed.
            layout.go_to(Some(1));
            assert_eq!(layout.opened.get()["Tides"], "seas/south.tide");
            layout.leave(1);
            assert_eq!(seen().as_deref(), Some("north"));
            assert_eq!(layout.opened.get()["Tides"], "seas/north.tide");
            // A mode belongs to the scene.
            layout.show(Pane::Own("Dig"));
            assert!(seen().is_none() && layout.mode.get() == Some("Dig"));
            assert_eq!(layout.dock.get(), first);
            layout.leave(0);
            assert!(layout.screens.get().is_empty() && !layout.stacks(R).is_empty());
        });
        scope.dispose();
    }

    #[test]
    fn tabs_go_wherever_they_are_dropped() {
        let [(_, first), ..] = Dock::presets();
        // To the side of another panel.
        let mut dock = first.clone();
        dock.put(Pane::Console, Pane::Inspector, Side::Bottom);
        assert!(dock.is_sound() && dock.shows(Pane::Console) && dock.shows(Pane::Project));
        let places = dock.stacks(R);
        let at = |pane| {
            places
                .iter()
                .find(|s| s.panes.contains(&pane))
                .unwrap()
                .rect
        };
        assert!(at(Pane::Console).y() > at(Pane::Inspector).max.y);
        assert_eq!(at(Pane::Console).x(), at(Pane::Inspector).x());
        // The only tab of a place closes that place.
        dock.put(Pane::Hierarchy, Pane::Inspector, Side::Tabs(0));
        assert!(panes(&dock).contains(&vec![Pane::Hierarchy, Pane::Inspector]));
        assert_eq!(panes(&dock).len(), 4);
        // Within its own tabs only the order changes.
        let mut dock = first.clone();
        dock.put(Pane::Project, Pane::Project, Side::Tabs(3));
        assert!(panes(&dock).contains(&vec![
            Pane::Console,
            Pane::Gems,
            Pane::Project,
            Pane::Controls
        ]));
        // From its own tabs to their side.
        dock.put(Pane::Game, Pane::Game, Side::Right);
        assert!(dock.shows(Pane::Scene) && dock.shows(Pane::Game) && dock.is_sound());
        // Alone onto itself nothing happens.
        let before = dock.clone();
        dock.put(Pane::Inspector, Pane::Inspector, Side::Left);
        assert_eq!(dock, before);
    }

    #[test]
    fn closed_panels_come_back() {
        let [(_, mut dock), ..] = Dock::presets();
        for pane in Pane::ALL {
            dock.close(pane);
            assert!(dock.is_sound(), "{dock:?}");
        }
        // The last one stays.
        assert_eq!(panes(&dock).len(), 1);
        for pane in Pane::ALL {
            dock.show(pane);
            assert!(dock.shows(pane) && dock.is_sound());
        }
    }
}
