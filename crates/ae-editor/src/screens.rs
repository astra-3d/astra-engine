//! The scene, and files that are open in screens of their own: a tab for each at the top of the
//! window.

use crate::document::Document;
use crate::look::{self, IconText};
use astra::layout::{Extent, SizeHint};
use astra::reactive::untrack;
use astra::ui::{
    AccessItem, AccessState, Element, Event, EventCx, MeasureCx, PaintCx, Propagation, Role, Widget,
};
use astra::widgets::TextCache;
use astra::{Point, PointerButton, Rect};
use serde::{Deserialize, Serialize};

/// Before the name, where the icon is, and after it, where the cross is.
const BEFORE: f32 = 32.;
const AFTER: f32 = 28.;
/// A name that is longer is cut.
const WIDEST: f32 = 220.;
const HIGH: f32 = 28.;

/// A panel that fills the window, with the file that is open in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub panel: String,
    pub file: Option<String>,
}

impl Screen {
    /// The name of the file without its folders and its ending.
    pub fn title(&self) -> String {
        let Some(file) = &self.file else {
            return self.panel.clone();
        };
        let name = std::path::Path::new(file).file_stem();
        name.map_or_else(|| file.clone(), |n| n.to_string_lossy().into_owned())
    }
}

/// The tabs. The first one is the scene.
pub fn tabs(document: Document) -> Element {
    Element::new(Tabs {
        document,
        texts: Vec::new(),
        icons: Vec::new(),
        pointer: None,
    })
}

struct Tabs {
    document: Document,
    texts: Vec<TextCache>,
    icons: Vec<IconText>,
    pointer: Option<Point>,
}

impl Tabs {
    /// The names, each with whether it is in front.
    fn names(&self) -> Vec<(String, bool)> {
        let front = self.document.layout.front.get();
        let dot = if self.document.is_changed() {
            "  •"
        } else {
            ""
        };
        let scene = format!("{}{dot}", self.document.title());
        let screens = self.document.layout.screens.get();
        let screens = screens.iter().map(Screen::title).enumerate();
        let screens = screens.map(|(i, name)| (name, front == Some(i)));
        std::iter::once((scene, front.is_none()))
            .chain(screens)
            .collect()
    }
    fn places(r: Rect, names: &[(String, bool)]) -> Vec<Rect> {
        let wide = |(name, _): &(String, bool)| {
            (BEFORE + look::panel_width(name) + AFTER)
                .min(WIDEST)
                .ceil()
        };
        let wide: Vec<f32> = names.iter().map(wide).collect();
        // They get narrower rather than being cut off.
        let less = (r.width() / wide.iter().sum::<f32>().max(1.)).min(1.);
        let mut x = r.x();
        let place = |w: f32| {
            let tab = Rect::from_xywh(x, r.max.y - HIGH, w * less, HIGH);
            x += w * less;
            tab
        };
        wide.into_iter().map(place).collect()
    }
    fn cross(tab: Rect) -> Rect {
        Rect::from_xywh(tab.max.x - 24., tab.center().y - 9., 18., 18.)
    }
}

impl Widget for Tabs {
    fn measure(&mut self, _: &mut MeasureCx<'_>) -> SizeHint {
        SizeHint::new(Extent::expanding(0., 0.), Extent::fixed(HIGH))
    }
    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let names = self.names();
        self.texts.resize_with(names.len(), TextCache::default);
        self.icons.resize_with(names.len() * 2, IconText::default);
        let pointer = self.pointer.filter(|_| cx.is_hovered());
        let screens = self.document.layout.screens.get();
        for (i, tab) in Self::places(cx.rect(), &names).into_iter().enumerate() {
            let (name, is_front) = &names[i];
            let is_near = pointer.is_some_and(|p| tab.contains(p));
            if *is_front {
                cx.list().fill_rect(tab, look::BAR);
                let line = Rect::from_xywh(tab.x(), tab.y(), tab.width(), 2.);
                cx.list().fill_rect(line, look::SELECTED);
            }
            let ink = if *is_front || is_near {
                look::TITLE
            } else {
                look::LABEL
            };
            let icon = match i.checked_sub(1) {
                None => look::SCENE,
                Some(i) => self.document.layout.icon_of(&screens[i].panel),
            };
            let at = Point::new(tab.x() + 17., tab.center().y);
            self.icons[i * 2].paint(cx, icon, at, 16., ink);
            let has_cross = i > 0 && (*is_front || is_near) && tab.width() > 70.;
            let end = tab.max.x - if has_cross { AFTER } else { 8. };
            let room = (end - tab.x() - BEFORE).max(0.);
            let text = self.texts[i].get_elided(cx.fonts(), name, &look::panel(), room);
            let y = (tab.center().y - text.size().height / 2.).round();
            let corner = Point::new((tab.x() + BEFORE).round(), y);
            cx.list().text(corner, &text, ink);
            if has_cross {
                let cross = Self::cross(tab);
                let is_on = pointer.is_some_and(|p| cross.contains(p));
                let ink = if is_on { look::TITLE } else { look::LABEL };
                self.icons[i * 2 + 1].paint(cx, look::CROSS, cross.center(), 12., ink);
            }
        }
    }
    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> Propagation {
        let layout = self.document.layout;
        match event {
            Event::PointerMove { position } => {
                self.pointer = Some(*position);
                cx.request_paint();
            }
            Event::PointerDown {
                position, button, ..
            } => {
                let places = untrack(|| Self::places(cx.rect(), &self.names()));
                let Some(i) = places.iter().position(|t| t.contains(*position)) else {
                    return Propagation::Continue;
                };
                let screen = i.checked_sub(1);
                let is_cross = Self::cross(places[i]).contains(*position);
                match (button, screen) {
                    (PointerButton::Primary, Some(screen)) if is_cross => layout.leave(screen),
                    (PointerButton::Middle, Some(screen)) => layout.leave(screen),
                    (PointerButton::Primary, _) => layout.go_to(screen),
                    _ => return Propagation::Continue,
                }
            }
            _ => return Propagation::Continue,
        }
        Propagation::Stop
    }
    fn role(&self) -> Role {
        Role::TabList
    }
    fn label(&self) -> Option<String> {
        Some("Open files".into())
    }
    fn access_items(&self, rect: Rect, _: &astra::style::Styles) -> Vec<AccessItem> {
        let names = untrack(|| self.names());
        let places = Self::places(rect, &names);
        let items = names.into_iter().zip(places).enumerate();
        let items = items.map(|(i, ((name, is_front), rect))| AccessItem {
            role: Role::Tab,
            label: if i == 0 {
                format!("Scene {name}")
            } else {
                format!("File {name}")
            },
            state: AccessState {
                selected: Some(is_front),
                ..Default::default()
            },
            rect,
            ..Default::default()
        });
        items.collect()
    }
}
