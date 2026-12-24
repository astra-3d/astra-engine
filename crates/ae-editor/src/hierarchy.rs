//! The objects of the scene, in each other as they belong to each other.

use crate::bars;
use crate::dock::Pane;
use crate::document::Document;
use crate::look::{self, IconText};
use crate::parts::{button, search as search_field};
use crate::rows::{self, HIGH, Seen};
use astra::layout::{Extent, SizeHint};
use astra::reactive::{Signal, signal, untrack};
use astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::{Dialog, Dropdown, TextCache};
use astra::{CursorIcon, Key, NamedKey, Point, PointerButton, Rect};
use astra_engine_client::scene::ObjectId;
use std::rc::Rc;

/// How much further in children are.
const IN: f32 = 14.;

pub fn hierarchy(document: Document) -> Element {
    let search = signal(String::new());
    let field = search_field(search, "Search", "Search objects");
    let add = button(look::PLUS, "Add an object", move |cx| {
        let entries = untrack(|| bars::objects(document, None));
        Dropdown::new(entries).open(cx);
    });
    let seen = Seen::default();
    let list = List {
        document,
        search,
        seen: Rc::clone(&seen),
        held: None,
        over: None,
        slots: vec![],
    };
    rows::framed(vec![field, add], &seen, list)
}

/// What a row shows.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    id: ObjectId,
    name: String,
    depth: usize,
    is_on: bool,
    off: bool,
    /// Whether its children are shown, if it has some.
    open: Option<bool>,
    icon: Option<String>,
    is_link: bool,
}
/// Where dragged objects go.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Target {
    parent: Option<ObjectId>,
    before: Option<ObjectId>,
    /// The row to mark, and whether as a whole or by a line above or below it.
    row: usize,
    mark: Mark,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Mark {
    Above,
    Whole,
    Below,
}
#[derive(Default)]
struct Slot {
    name: TextCache,
    icons: [IconText; 3],
}
struct List {
    document: Document,
    search: Signal<String>,
    seen: Seen,
    /// The object that was pressed, where, and whether it has been dragged away since.
    held: Option<(ObjectId, Point, bool)>,
    over: Option<Point>,
    slots: Vec<Slot>,
}
impl List {
    fn items(&self) -> Vec<Item> {
        let scene = self.document.scene();
        let search = self.search.get().to_lowercase();
        let closed = self.document.closed.get();
        // Everything deeper than this is in a closed one.
        let mut hidden_below = usize::MAX;
        let mut items = vec![];
        for branch in scene.tree() {
            let object = branch.object;
            if search.is_empty() {
                if branch.depth > hidden_below {
                    continue;
                }
                hidden_below = usize::MAX;
            } else if !object.name.to_lowercase().contains(&search) {
                continue;
            }
            let is_open = !closed.contains(&object.id);
            if !is_open && branch.has_children {
                hidden_below = branch.depth;
            }
            items.push(Item {
                id: object.id,
                name: object.name.clone(),
                depth: if search.is_empty() { branch.depth } else { 0 },
                is_on: branch.is_on,
                off: object.off,
                open: (branch.has_children && search.is_empty()).then_some(is_open),
                icon: object.parts.first().map(|p| p.kind.clone()),
                is_link: object.pattern.is_some(),
            });
        }
        items
    }
    fn caret(row: Rect, depth: usize) -> Rect {
        let x = row.x() + 10. + depth as f32 * IN;
        Rect::from_xywh(x, row.y(), 16., row.height())
    }
    fn eye(row: Rect) -> Rect {
        Rect::from_xywh(row.max.x - 32., row.y(), 22., row.height())
    }
    fn target(&self, r: Rect, p: Point, items: &[Item]) -> Option<Target> {
        if !self.seen.get().contains(p) {
            return None;
        }
        let scene = self.document.now();
        let Some(i) = rows::row_at(r, HIGH, items.len(), p.y) else {
            // Below all of them.
            return Some(Target {
                parent: None,
                before: None,
                row: items.len().saturating_sub(1),
                mark: Mark::Below,
            });
        };
        let item = &items[i];
        let parent = scene.get(item.id)?.parent;
        let part = (p.y - r.y()) / HIGH - i as f32;
        Some(if part < 0.25 {
            Target {
                parent,
                before: Some(item.id),
                row: i,
                mark: Mark::Above,
            }
        } else if part < 0.75 {
            Target {
                parent: Some(item.id),
                before: None,
                row: i,
                mark: Mark::Whole,
            }
        } else {
            let first = |parent: Option<ObjectId>, after: Option<ObjectId>| {
                let mut all = scene.objects().iter().filter(|o| o.parent == parent);
                if after.is_some() {
                    all.find(|o| Some(o.id) == after);
                }
                all.next().map(|o| o.id)
            };
            let is_open = item.open == Some(true);
            let parent = if is_open { Some(item.id) } else { parent };
            let after = (!is_open).then_some(item.id);
            Target {
                parent,
                before: first(parent, after),
                row: i,
                mark: Mark::Below,
            }
        })
    }
    fn dragged(&self) -> Vec<ObjectId> {
        let ids = self.document.selected();
        match self.held {
            Some((id, ..)) if !ids.contains(&id) => vec![id],
            _ => ids,
        }
    }
    /// Selects from the last selected one up to this one.
    fn select_to(&self, items: &[Item], to: usize) {
        let last = self.document.selected().last().copied();
        let from = items.iter().position(|i| Some(i.id) == last).unwrap_or(to);
        let (low, high) = (from.min(to), from.max(to));
        let mut ids: Vec<_> = items[low..=high].iter().map(|i| i.id).collect();
        if to < from {
            ids.reverse();
        }
        self.document.select(ids);
    }
    fn open(&self, id: ObjectId, open: bool) {
        self.document.closed.update(|c| {
            if open {
                c.remove(&id);
            } else {
                c.insert(id);
            }
        });
    }
    fn walk(&self, cx: &mut EventCx<'_>, items: &[Item], by: isize) {
        let last = self.document.selected().last().copied();
        let at = items.iter().position(|i| Some(i.id) == last);
        let next = at.map_or(0, |at| at.saturating_add_signed(by));
        let next = next.min(items.len().saturating_sub(1));
        if let Some(item) = items.get(next) {
            self.document.select(vec![item.id]);
            cx.reveal(rows::row(cx.rect(), HIGH, next));
        }
    }
}
/// Asks for another name.
pub fn rename(cx: &mut EventCx<'_>, document: Document) {
    let Some(object) = untrack(|| document.active().and_then(|id| document.object(id))) else {
        return;
    };
    let id = object.id;
    Dialog::prompt(cx, "Rename", object.name, move |name| {
        document.change(|s| {
            if let Some(object) = s.get_mut(id).filter(|_| !name.trim().is_empty()) {
                object.name = name.trim().into();
            }
        });
    });
}
impl Widget for List {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        // Some room below, to click on nothing and to drop things there.
        let high = self.items().len() as f32 * HIGH + 60.;
        SizeHint::new(Extent::expanding(0., 0.), Extent::expanding(high, high))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let r = cx.rect();
        let items = self.items();
        let search = self.search.get().to_lowercase();
        let selection = self.document.selection.get();
        let seen = rows::range(&self.seen, r, HIGH, items.len());
        let over = self.over.filter(|_| cx.is_hovered());
        let near = over.and_then(|p| rows::row_at(r, HIGH, items.len(), p.y));
        let target = match (self.held, self.over) {
            (Some((.., true)), Some(p)) => self.target(r, p, &items),
            _ => None,
        };
        for i in seen.clone() {
            let (item, row) = (&items[i], rows::row(r, HIGH, i));
            let middle = row.center().y;
            let selected = selection.contains(&item.id);
            rows::ground(cx, row, selected, near == Some(i));
            let slot = rows::slot(&mut self.slots, i, &seen);
            let [caret, icon, eye] = &mut slot.icons;
            let at = Self::caret(row, item.depth);
            if let Some(open) = item.open {
                let glyph = if open { look::DOWN } else { look::RIGHT };
                caret.paint(cx, glyph, at.center(), 11., look::LABEL);
            }
            let (glyph, color) = match &item.icon {
                _ if item.is_link => (look::OBJECT, look::EDGE),
                Some(kind) => look::part(kind),
                None => (look::OBJECT, look::LABEL),
            };
            let color = if item.is_on { color } else { look::WIRE };
            icon.paint(cx, glyph, Point::new(at.max.x + 10., middle), 16., color);
            let ink = match (item.is_on, selected) {
                (false, _) => look::WIRE,
                (_, true) => astra::Color::WHITE,
                _ => look::TITLE,
            };
            let room = [at.max.x + 24., row.max.x - 36.];
            rows::found(cx, &mut slot.name, (&item.name, &search), room, middle, ink);
            if item.off || near == Some(i) {
                let glyph = if item.off { look::EYE_OFF } else { look::EYE };
                eye.paint(cx, glyph, Self::eye(row).center(), 15., look::LABEL);
            }
        }
        if let Some(target) = target {
            let row = rows::row(r, HIGH, target.row);
            let depth = items.get(target.row).map_or(0, |i| i.depth);
            let x = Self::caret(row, depth).x();
            let line = |y: f32| Rect::new(x, y - 1., row.max.x - 8., y + 1.);
            match target.mark {
                Mark::Whole => {
                    let edge = astra::render::Border::new(1.5, look::EDGE);
                    let whole = row.inflate(-6., -1.);
                    cx.list().stroke_rounded_rect(whole, 4., edge);
                }
                Mark::Above => cx.list().fill_rect(line(row.y()), look::EDGE),
                Mark::Below => cx.list().fill_rect(line(row.max.y), look::EDGE),
            }
        }
        if cx.shows_focus() && selection.is_empty() {
            let ring = astra::render::Border::new(1.5, look::SELECTED);
            let seen = self.seen.get().inflate(-2., -2.);
            cx.list().stroke_rounded_rect(seen, 4., ring);
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let (r, document) = (cx.rect(), self.document);
        let items = untrack(|| self.items());
        match event {
            Event::PointerDown {
                position,
                button,
                clicks,
            } => {
                cx.request_focus();
                let i = rows::row_at(r, HIGH, items.len(), position.y);
                let Some(i) = i else {
                    document.select(vec![]);
                    if *button == PointerButton::Secondary {
                        let entries = untrack(|| bars::objects(document, None));
                        let at = Rect::from_xywh(position.x, position.y, 0., 0.);
                        Dropdown::new(entries).open_at(cx, at);
                    }
                    return Propagation::Stop;
                };
                let (item, row) = (&items[i], rows::row(r, HIGH, i));
                let held = cx.modifiers();
                if *button == PointerButton::Secondary {
                    if !document.selected().contains(&item.id) {
                        document.select(vec![item.id]);
                    }
                    let entries = untrack(|| bars::on_objects(document));
                    let at = Rect::from_xywh(position.x, position.y, 0., 0.);
                    Dropdown::new(entries).open_at(cx, at);
                } else if *button != PointerButton::Primary {
                    return Propagation::Continue;
                } else if Self::eye(row).contains(*position) {
                    document.switch(&[item.id]);
                } else if item.open.is_some() && Self::caret(row, item.depth).contains(*position) {
                    self.open(item.id, item.open == Some(false));
                } else if *clicks == 2 {
                    document.focus();
                    document.layout.show(Pane::Scene);
                } else if held.shift {
                    self.select_to(&items, i);
                } else if held.command() {
                    document.toggle(item.id);
                } else {
                    // One of several is only selected alone if nothing is dragged.
                    if !document.selected().contains(&item.id) {
                        document.select(vec![item.id]);
                    }
                    self.held = Some((item.id, *position, false));
                }
            }
            Event::PointerMove { position } => {
                self.over = Some(*position);
                if let Some((_, from, away)) = &mut self.held {
                    let by = *position - *from;
                    *away |= by.x.hypot(by.y) > 6.;
                    if *away {
                        cx.set_cursor(CursorIcon::Grabbing);
                    }
                }
                cx.request_paint();
            }
            Event::PointerUp { position, .. } => {
                let target = self.target(r, *position, &items);
                let ids = self.dragged();
                match self.held.take() {
                    Some((id, _, false)) => document.select(vec![id]),
                    Some(_) => {
                        if let Some(target) = target {
                            let put =
                                document.change(|s| s.put(&ids, target.parent, target.before));
                            if let Some(parent) = target.parent.filter(|_| put) {
                                self.open(parent, true);
                            }
                        }
                    }
                    None => {}
                }
                cx.set_cursor(CursorIcon::Default);
                cx.request_paint();
            }
            Event::PointerLeave | Event::WindowFocusLost => {
                self.over = None;
                self.held = None;
                cx.request_paint();
            }
            Event::Key(k) if k.pressed && !cx.modifiers().command() => {
                let active = untrack(|| document.active());
                let item = items.iter().find(|i| Some(i.id) == active);
                match &k.key {
                    Key::Named(NamedKey::ArrowUp) => self.walk(cx, &items, -1),
                    Key::Named(NamedKey::ArrowDown) => self.walk(cx, &items, 1),
                    Key::Named(NamedKey::ArrowRight) => match item {
                        Some(i) if i.open == Some(false) => self.open(i.id, true),
                        _ => self.walk(cx, &items, 1),
                    },
                    Key::Named(NamedKey::ArrowLeft) => match item {
                        Some(i) if i.open == Some(true) => self.open(i.id, false),
                        Some(i) => {
                            if let Some(parent) = document.now().get(i.id).and_then(|o| o.parent) {
                                document.select(vec![parent]);
                            }
                        }
                        None => {}
                    },
                    Key::Named(NamedKey::Enter) => rename(cx, document),
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn accepts_focus(&self) -> bool {
        true
    }
    fn role(&self) -> Role {
        Role::List
    }
    fn label(&self) -> Option<String> {
        Some("Objects".into())
    }
    fn access_items(&self, rect: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        untrack(|| {
            let items = self.items();
            let selection = self.document.selection.get();
            let seen = rows::range(&self.seen, rect, HIGH, items.len());
            let item = |i: usize| AccessItem {
                role: Role::ListItem,
                label: items[i].name.clone(),
                state: AccessState {
                    selected: Some(selection.contains(&items[i].id)),
                    ..Default::default()
                },
                rect: rows::row(rect, HIGH, i),
                ..Default::default()
            };
            seen.map(item).collect()
        })
    }
}
